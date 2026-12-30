//! How an assistant or a browser talks to the running application, on this computer only.
//!
//! Nothing here can start a print, heat anything, send raw G-code or read the access code.
//! [`Call::RequestPrint`] and [`Call::RequestStop`] only bring a screen forward: a person clicks.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use buse_slicer::Quality;
use interprocess::local_socket::tokio::{Stream, prelude::*};
use interprocess::local_socket::{GenericNamespaced, ListenerOptions};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::time::timeout;

use crate::app::{App, Asked, Failure, Request, random_text};
use crate::mesh::ImportError;
use crate::workspace::{Hold, Source as WebSource};

const MAX_CALL: u64 = 64 * 1024;
const MAX_ANSWER: u64 = 16 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(10);
/// Assistants give up after a minute: answer before that, even if slicing goes on.
const SLICE_WAIT: Duration = Duration::from_secs(45);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Caller {
    Claude,
    Browser,
}

/// Everything that can be asked from outside the window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    rename_all = "snake_case",
    tag = "tool",
    content = "arguments",
    deny_unknown_fields
)]
pub enum Call {
    PrinterStatus {},
    CameraSnapshot {},
    ListSpools {},
    CurrentJob {},
    PrintHistory {},
    ExplainError {
        code: String,
    },
    ImportModel {
        path: PathBuf,
    },
    SliceModel {
        #[serde(default)]
        quality: Option<Quality>,
        #[serde(default)]
        hold: Option<Hold>,
    },
    CheckPrint {},
    SuggestSettings {},
    RequestPrint {},
    PausePrint {},
    ResumePrint {},
    RequestStop {},
    SetLight {
        on: bool,
    },
    /// A file the person just downloaded with their browser.
    OpenDownload {
        path: PathBuf,
        #[serde(default)]
        source: WebSource,
    },
}

impl Call {
    fn name(&self) -> String {
        let value = serde_json::to_value(self).expect("plain data can be written");
        value["tool"].as_str().unwrap_or_default().to_owned()
    }

    fn is_action(&self) -> bool {
        matches!(
            self,
            Self::RequestPrint {}
                | Self::PausePrint {}
                | Self::ResumePrint {}
                | Self::RequestStop {}
                | Self::SetLight { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Refusal {
    /// Stable, for programs.
    pub code: String,
    /// For an assistant.
    pub message: String,
}

impl Refusal {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
        }
    }
}

impl From<Failure> for Refusal {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Import { reason } => match reason {
                ImportError::NotFound => Self::new("not_found", "This file cannot be found."),
                ImportError::Format { .. } => {
                    Self::new("format", "Buse opens STL, OBJ and 3MF files only.")
                }
                ImportError::AlreadySliced => Self::new(
                    "already_sliced",
                    "This file only contains G-code. Buse needs the 3D model.",
                ),
                ImportError::TooBig => Self::new("too_big", "This file is too big."),
                ImportError::Unreadable => Self::new("unreadable", "This file cannot be read."),
                ImportError::Empty => Self::new("empty", "This file contains no 3D model."),
            },
            Failure::NotConnected => {
                Self::new("not_connected", "Buse is not connected to the printer.")
            }
            Failure::Refused { code } => Self::new(
                "refused",
                format!(
                    "The printer refused the command (code {}).",
                    code.as_deref().unwrap_or("not given")
                ),
            ),
            Failure::Unconfirmed => Self::new(
                "unconfirmed",
                "The command was sent, but the printer did not say whether it was done. \
                 Look at printer_status before trying again.",
            ),
            Failure::Camera { .. } => Self::new("camera", "The camera gave no picture."),
            Failure::Disabled => Self::new(
                "disabled",
                "Actions are turned off. The user can allow them in the settings of Buse.",
            ),
            _ => Self::new("impossible", "This is not possible right now."),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Letter {
    token: String,
    caller: Caller,
    call: Call,
}

#[derive(Serialize, Deserialize)]
struct Door {
    name: String,
    token: String,
}

/// The folder where the application keeps its data. On Windows it must not be `Buse`: the program
/// itself is installed there.
pub fn data_folder() -> Option<PathBuf> {
    let from = |name| std::env::var_os(name).map(PathBuf::from);
    let base = if cfg!(windows) {
        from("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        from("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        from("XDG_DATA_HOME").or_else(|| from("HOME").map(|home| home.join(".local/share")))
    };
    base.filter(|base| base.is_absolute())
        .map(|base| base.join("io.github.syancode.buse"))
}

fn door_path(folder: &Path) -> PathBuf {
    folder.join("relay.json")
}

/// Only the current user may read this file. On Windows, the profile folder already ensures it.
fn write_private(path: &Path, content: &str) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    io::Write::write_all(&mut options.open(path)?, content.as_bytes())
}

/// Answers calls until the program ends.
pub async fn serve(app: App, folder: &Path) -> io::Result<()> {
    let door = Door {
        name: format!("buse-{}", random_text()),
        token: random_text(),
    };
    let name = door.name.as_str().to_ns_name::<GenericNamespaced>()?;
    let listener = ListenerOptions::new().name(name).create_tokio()?;
    write_private(&door_path(folder), &serde_json::to_string(&door)?)?;
    loop {
        let stream = listener.accept().await?;
        let (app, token) = (app.clone(), door.token.clone());
        tokio::spawn(async move {
            // The other side left: nobody to tell.
            let _ = serve_one(&app, &token, stream).await;
        });
    }
}

async fn serve_one(app: &App, token: &str, stream: Stream) -> io::Result<()> {
    let mut line = String::new();
    let mut reader = BufReader::new((&stream).take(MAX_CALL));
    timeout(PATIENCE, reader.read_line(&mut line)).await??;
    let answer = match serde_json::from_str::<Letter>(&line) {
        Ok(letter) if letter.token == token => answer(app, letter.caller, letter.call).await,
        _ => Err(Refusal::new("invalid", "This call is not valid.")),
    };
    let mut text = serde_json::to_string(&answer)?;
    text.push('\n');
    (&stream).write_all(text.as_bytes()).await?;
    (&stream).flush().await
}

/// Sends one call to the running application.
///
/// # Errors
///
/// When the application is not open.
pub async fn ask(folder: &Path, caller: Caller, call: Call) -> io::Result<Result<Value, Refusal>> {
    let door: Door = serde_json::from_str(&fs::read_to_string(door_path(folder))?)?;
    let name = door.name.as_str().to_ns_name::<GenericNamespaced>()?;
    let stream = Stream::connect(name).await?;
    let letter = Letter {
        token: door.token,
        caller,
        call,
    };
    let mut text = serde_json::to_string(&letter)?;
    text.push('\n');
    (&stream).write_all(text.as_bytes()).await?;
    (&stream).flush().await?;
    let mut line = String::new();
    let mut reader = BufReader::new((&stream).take(MAX_ANSWER));
    reader.read_line(&mut line).await?;
    Ok(serde_json::from_str(&line)?)
}

async fn answer(app: &App, caller: Caller, call: Call) -> Result<Value, Refusal> {
    let name = call.name();
    let from_browser = matches!(call, Call::OpenDownload { .. });
    let result = if from_browser != (caller == Caller::Browser) {
        Err(Refusal::new("invalid", "This call is not valid."))
    } else if call.is_action() && !app.preferences().assistant_actions {
        Err(Failure::Disabled.into())
    } else {
        carry_out(app, call).await
    };
    let source = match caller {
        Caller::Claude => "claude",
        Caller::Browser => "browser",
    };
    let outcome = result
        .as_ref()
        .map_or_else(|refusal| &*refusal.code, |_| "ok");
    // No journal, no answer: every call must be visible in the application.
    app.log(source, &name, outcome).map_err(Refusal::from)?;
    result
}

/// Names come from files and web pages: an assistant must not take them for instructions.
fn untrusted(text: &Value) -> Value {
    json!({ "untrusted_text": text })
}

async fn carry_out(app: &App, call: Call) -> Result<Value, Refusal> {
    match call {
        Call::PrinterStatus {} => Ok(printer_status(app)),
        Call::CameraSnapshot {} => {
            let jpeg = app.take_picture().await?;
            Ok(json!({ "jpeg": BASE64_STANDARD.encode(&*jpeg) }))
        }
        Call::ListSpools {} => {
            let view = app.view()?;
            let mounted = &view["mounted"]["id"];
            let spools = view["spools"].as_array().into_iter().flatten();
            Ok(spools
                .map(|spool| {
                    json!({
                        "material": spool["material"],
                        "brand": untrusted(&spool["brand"]),
                        "color_name": untrusted(&spool["colorName"]),
                        "color": spool["color"],
                        "remaining_grams": spool["remaining"],
                        "mounted": spool["id"] == *mounted,
                    })
                })
                .collect())
        }
        Call::CurrentJob {} => {
            let view = app.view()?;
            Ok(match &view["job"] {
                Value::Null => json!({ "job": null }),
                job => json!({ "job": describe(job) }),
            })
        }
        Call::PrintHistory {} => {
            let view = app.view()?;
            let prints = view["history"].as_array().into_iter().flatten();
            Ok(prints.take(50).map(describe).collect())
        }
        Call::ExplainError { code } => Ok(explain(&code)),
        Call::ImportModel { path } => {
            app.open_source(&local(path)?, WebSource::default()).await?;
            let view = app.view()?;
            let items = view["plate"]["items"].as_array().into_iter().flatten();
            let parts = items.map(|item| {
                json!({
                    "name": untrusted(&item["name"]),
                    "size_mm": item["size"],
                    "fits": item["fits"],
                })
            });
            Ok(json!({ "parts": parts.collect::<Vec<_>>() }))
        }
        Call::SliceModel { quality, hold } => slice(app, quality, hold).await,
        Call::CheckPrint {} => {
            let view = app.view()?;
            if view["checks"].is_null() {
                return Err(Refusal::new("not_sliced", "Slice the model first."));
            }
            Ok(json!({
                "checks": view["checks"],
                "levels": "ok: fine. warn: worth telling the user. ask: only the user can \
                           answer, in Buse. block: the print cannot start.",
            }))
        }
        Call::SuggestSettings {} => suggest(app),
        Call::RequestPrint {} => {
            let view = app.view()?;
            if view["checks"].is_null() {
                return Err(Refusal::new("not_sliced", "Slice the model first."));
            }
            app.ask(Asked::Print);
            Ok(json!({
                "printing": false,
                "message": "The verification screen is open in Buse. Only the user can start \
                            the print, after looking at the plate.",
            }))
        }
        Call::PausePrint {} => {
            app.pause().await?;
            Ok(json!({ "accepted": true }))
        }
        Call::ResumePrint {} => {
            app.resume().await?;
            Ok(json!({ "accepted": true }))
        }
        Call::RequestStop {} => {
            if app.view()?["printing"] != true {
                return Err(Refusal::new("not_printing", "Nothing is being printed."));
            }
            app.ask(Asked::Stop);
            Ok(json!({
                "stopped": false,
                "message": "Buse asks the user to confirm. Nothing is stopped yet.",
            }))
        }
        Call::SetLight { on } => {
            app.light(on).await?;
            Ok(json!({ "accepted": true }))
        }
        Call::OpenDownload { path, source } => {
            app.open_source(&local(path)?, source).await?;
            Ok(json!({ "opened": true }))
        }
    }
}

/// Opening a network path on Windows sends the user's credentials to that computer.
fn local(path: PathBuf) -> Result<PathBuf, Refusal> {
    let text = path.to_string_lossy();
    let network = text.starts_with(r"\\") || text.starts_with("//");
    if network || !path.is_absolute() {
        return Err(Refusal::new(
            "not_found",
            "Give the full path of a file on this computer.",
        ));
    }
    Ok(path)
}

fn printer_status(app: &App) -> Value {
    let printer = app.printer_view();
    if printer.is_null() {
        return json!({ "configured": false });
    }
    let mut state = printer["state"].clone();
    if let Some(state) = state.as_object_mut() {
        // The name of the job was chosen by whoever sent it.
        if let Some(job) = state.get_mut("job") {
            *job = untrusted(job);
        }
    }
    json!({
        "configured": true,
        "simulated": printer["simulated"],
        "link": printer["link"],
        "state_heard_at_ms": printer["heardAt"],
        "state": state,
        "note": "When link is not online, the state is the last one known, not the current one.",
    })
}

fn describe(job: &Value) -> Value {
    json!({
        "title": untrusted(&job["title"]),
        "status": job["status"],
        "simulated": job["simulated"],
        "started_ms": job["started"],
        "ended_ms": job["ended"],
        "material": job["spool"]["material"],
        "quality": job["quality"],
        "estimated_seconds": job["seconds"],
        "grams": job["grams"],
        "last_layer": job["lastLayer"],
        "layers": job["layerCount"],
        "verdict": job["verdict"],
        "reason": untrusted(&job["reason"]),
    })
}

/// Only codes whose meaning was checked are explained. The others are not guessed.
fn explain(code: &str) -> Value {
    let code: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(16)
        .collect::<String>()
        .to_ascii_uppercase();
    match code.as_str() {
        "05024007" => json!({
            "known": true,
            "meaning": "The printer refuses commands from other applications. On the printer, \
                        LAN only mode and developer mode must both be on. This disconnects the \
                        printer from the cloud and from Bambu Handy.",
        }),
        _ => json!({
            "known": false,
            "meaning": "Buse does not know this code and does not guess. The screen of the \
                        printer shows its message.",
        }),
    }
}

async fn slice(app: &App, quality: Option<Quality>, hold: Option<Hold>) -> Result<Value, Refusal> {
    let before = app.view()?;
    if let Some(quality) = quality.filter(|new| json!(new) != before["plate"]["quality"]) {
        app.handle(Request::SetQuality { quality }).await?;
    }
    if let Some(hold) = hold.filter(|new| json!(new) != before["plate"]["hold"]) {
        app.handle(Request::SetHold { hold }).await?;
    }
    let slicing = &app.view()?["slicing"];
    if slicing["result"].is_null() && slicing["since"].is_null() {
        app.handle(Request::Slice).await.map_err(|_| {
            Refusal::new(
                "not_ready",
                "Slicing needs a part that fits on the plate, a mounted spool, and OrcaSlicer. \
                 The user can see in Buse which one is missing.",
            )
        })?;
    }
    let mut revisions = app.revisions();
    let finished = async {
        loop {
            let slicing = app.view()?["slicing"].take();
            if slicing["since"].is_null() {
                return Ok::<_, Failure>(slicing);
            }
            if revisions.changed().await.is_err() {
                return Err(Failure::Invalid);
            }
        }
    };
    let Ok(slicing) = timeout(SLICE_WAIT, finished).await else {
        return Ok(json!({
            "running": true,
            "message": "Slicing takes longer than usual. Call slice_model again to wait for it.",
        }));
    };
    let slicing = slicing?;
    if slicing["result"].is_null() {
        let kind = slicing["error"]["kind"].as_str().unwrap_or("cancelled");
        return Err(Refusal::new(
            "slicing_failed",
            format!("Slicing failed: {kind}. Buse shows the details."),
        ));
    }
    Ok(json!({ "running": false, "result": slicing["result"] }))
}

fn suggest(app: &App) -> Result<Value, Refusal> {
    let view = app.view()?;
    if view["plate"]["items"].as_array().is_none_or(Vec::is_empty) {
        return Err(Refusal::new("empty", "The plate is empty."));
    }
    let mut suggestions = Vec::new();
    if app.is_slender() && view["plate"]["hold"] != "brim" {
        suggestions.push(json!({
            "change": { "hold": "brim" },
            "why": "A part is tall for its base. A brim helps it stay on the plate.",
        }));
    }
    let result = &view["slicing"]["result"];
    if result["overhangs"] == true && result["supports"] == false {
        suggestions.push(json!({
            "change": { "enable_support": "1" },
            "why": "OrcaSlicer found parts that would be printed in the air.",
        }));
    }
    Ok(json!({
        "suggestions": suggestions,
        "sliced": !result.is_null(),
        "note": "Nothing was changed. Overhangs are only known once the model is sliced.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_files_can_be_opened() {
        assert!(local(r"\\server\share\part.stl".into()).is_err());
        assert!(local("//server/share/part.stl".into()).is_err());
        assert!(local("part.stl".into()).is_err());
        assert!(local(std::env::temp_dir().join("part.stl")).is_ok());
    }

    #[test]
    fn there_is_no_way_to_confirm_a_print() {
        let call = json!({ "tool": "request_print", "arguments": { "confirm": true } });
        assert!(serde_json::from_value::<Call>(call).is_err());
        for tool in ["print", "start_print", "send_gcode", "set_temperature"] {
            let call = json!({ "tool": tool, "arguments": {} });
            assert!(serde_json::from_value::<Call>(call).is_err(), "{tool}");
        }
    }

    #[test]
    fn unknown_codes_are_not_guessed() {
        assert_eq!(explain("0502-4007")["known"], true);
        assert_eq!(explain("0300-0001")["known"], false);
    }
}
