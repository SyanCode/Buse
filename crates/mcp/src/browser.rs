//! Messages from the browser extension: a length, then JSON.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use buse_core::relay::{self, Call, Caller};
use serde_json::{Value, json};
use tokio::time::{Instant, sleep};

const MAX_MESSAGE: u32 = 64 * 1024;
const OPENING: Duration = Duration::from_secs(20);

pub fn read(input: &mut impl Read) -> io::Result<Value> {
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_ne_bytes(length);
    if length > MAX_MESSAGE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut message = vec![0; length as usize];
    input.read_exact(&mut message)?;
    Ok(serde_json::from_slice(&message)?)
}

pub fn write(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let message = message.to_string();
    output.write_all(&(message.len() as u32).to_ne_bytes())?;
    output.write_all(message.as_bytes())?;
    output.flush()
}

/// Opens the downloaded file in the application, starting it if needed.
pub async fn open(folder: &Path, message: Value, start: impl FnOnce() -> io::Result<()>) -> Value {
    let call = json!({ "tool": "open_download", "arguments": message });
    let Ok(call) = serde_json::from_value::<Call>(call) else {
        return json!({ "error": "invalid" });
    };
    let mut answer = relay::ask(folder, Caller::Browser, call.clone()).await;
    if answer.is_err() {
        if start().is_err() {
            return json!({ "error": "closed" });
        }
        let deadline = Instant::now() + OPENING;
        while answer.is_err() && Instant::now() < deadline {
            sleep(Duration::from_millis(200)).await;
            answer = relay::ask(folder, Caller::Browser, call.clone()).await;
        }
    }
    match answer {
        Ok(Ok(answer)) => answer,
        Ok(Err(refusal)) => json!({ "error": refusal.code }),
        Err(_) => json!({ "error": "closed" }),
    }
}

/// Starts the application installed next to this program.
pub fn start_application() -> io::Result<()> {
    let name = format!("buse{}", std::env::consts::EXE_SUFFIX);
    let application = std::env::current_exe()?.with_file_name(name);
    let mut command = Command::new(application);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // The browser ends its helpers' children with them, unless they leave its job.
    #[cfg(windows)]
    {
        const BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        const DETACHED: u32 = 0x0000_0008;
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            BREAKAWAY_FROM_JOB | DETACHED,
        );
    }
    command.spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_go_both_ways() {
        let message = json!({ "path": "/tmp/é.stl" });
        let mut wire = Vec::new();
        write(&mut wire, &message).unwrap();
        assert_eq!(read(&mut wire.as_slice()).unwrap(), message);
        assert!(read(&mut [0xff; 8].as_slice()).is_err());
    }
}
