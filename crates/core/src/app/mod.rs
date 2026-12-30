//! The application without its window. The window sends [`Request`]s and shows [`App::view`].

mod prepare;
mod printer;
mod view;

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use buse_printer::discovery::Announcement;
use buse_slicer::Quality;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::job::{Job, Status, Verdict};
use crate::mesh::{ImportError, Mesh};
use crate::plate::Transform;
use crate::spool::Spool;
use crate::store::{Call, Store, Table};
use crate::vault::Vault;
use crate::workspace::{Hold, Source, Workspace};

use prepare::{Engine, OpenFile, Slicing};
use printer::{Connection, Gate, Launch, Picture};

/// Everything the window can ask for. Assistants and browsers use the relay instead,
/// which cannot confirm or start a print.
#[derive(Debug, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "do",
    deny_unknown_fields
)]
pub enum Request {
    // Printer
    Search,
    Connect {
        host: String,
        serial: String,
        code: String,
    },
    /// Uses the simulator, clearly named as such.
    Demo,
    Reconnect,
    Disconnect,
    Watch {
        on: bool,
    },
    Light {
        on: bool,
    },

    // Slicing engine
    InstallEngine,
    CancelInstall,
    ChooseEngine {
        path: Option<PathBuf>,
    },

    // Spools
    SaveSpool {
        spool: Spool,
    },
    RemoveSpool {
        id: i64,
    },
    Mount {
        id: Option<i64>,
    },
    /// The answer to "did plastic come out of the nozzle?".
    Flowing {
        yes: bool,
    },
    Declare,

    // Plate
    Import {
        path: PathBuf,
        replace: bool,
    },
    ChoosePlate {
        index: usize,
    },
    Move {
        id: u32,
        transform: Transform,
    },
    Duplicate {
        id: u32,
    },
    Remove {
        id: u32,
    },
    Clear,
    /// Brings back the plate that was replaced or cleared.
    Restore,

    // Choices
    SetQuality {
        quality: Quality,
    },
    SetHold {
        hold: Hold,
    },
    SetSetting {
        key: String,
        value: Option<String>,
    },
    Slice,
    CancelSlice,

    // Printing
    /// Opens the verification screen and returns the ticket needed to print.
    Check,
    LeaveCheck,
    Print {
        ticket: String,
        answers: Answers,
    },
    CancelLaunch,
    DismissLaunch,
    Pause,
    Resume,
    Stop,
    DismissAsked,
    Sticks,

    // History
    Judge {
        id: i64,
        verdict: Option<Verdict>,
        reason: String,
    },
    Again {
        id: i64,
    },
    Forget {
        id: i64,
    },
    DismissJob,

    SetPreferences {
        preferences: Preferences,
    },
    CheckUpdate,
}

/// What the person in front of the printer answered. Everything counts as "no" by default.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Answers {
    pub empty_plate: bool,
    pub right_spool: bool,
    pub flowing: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Failure {
    /// This request makes no sense now, or its values are wrong.
    Invalid,
    Import {
        reason: ImportError,
    },
    NotConnected,
    Refused {
        code: Option<String>,
    },
    /// The command left, but nothing says whether it was carried out.
    Unconfirmed,
    /// A line of the verification list says no.
    Blocked,
    /// A question was not answered.
    NotAnswered,
    /// The ticket was already used, is too old, or was made for something else.
    Expired,
    /// The system's vault refused the access code.
    Vault {
        detail: String,
    },
    Camera {
        detail: String,
    },
    Network {
        detail: String,
    },
    Storage {
        detail: String,
    },
    /// Turned off in the settings.
    Disabled,
}

impl From<rusqlite::Error> for Failure {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage {
            detail: error.to_string(),
        }
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Storage {
            detail: error.to_string(),
        }
    }
}

impl From<ImportError> for Failure {
    fn from(reason: ImportError) -> Self {
        Self::Import { reason }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    /// `fr` or `en`. Follows the system when absent.
    pub language: Option<String>,
    /// `light` or `dark`. Follows the system when absent.
    pub theme: Option<String>,
    /// Lets an assistant pause, resume, switch the light, and ask for a print or a stop.
    pub assistant_actions: bool,
    /// The warning about unattended prints was read.
    pub warned: bool,
}

/// The spool on the holder, and what was answered about it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mounted {
    pub id: i64,
    pub right: bool,
    pub flowing: bool,
}

/// Why the window should come forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Asked {
    Prepare,
    Print,
    Stop,
}

pub(crate) struct State {
    preferences: Preferences,
    search: Option<Vec<Announcement>>,
    searching: bool,
    connection: Option<Connection>,
    engine: Engine,
    spools: Vec<Spool>,
    mounted: Option<Mounted>,
    workspace: Workspace,
    previous: Option<Workspace>,
    file: Option<OpenFile>,
    models: HashMap<String, Arc<Mesh>>,
    slicing: Slicing,
    gate: Option<Gate>,
    launch: Option<Launch>,
    launching: Option<JoinHandle<()>>,
    /// The running print, or the last one until it is dismissed.
    job: Option<Job>,
    asked: Option<Asked>,
    camera_error: Option<String>,
}

struct Inner {
    folder: PathBuf,
    store: Store,
    vault: Box<dyn Vault>,
    state: Mutex<State>,
    revision: watch::Sender<u64>,
    watching: watch::Sender<bool>,
    picture: watch::Sender<Option<Picture>>,
}

#[derive(Clone)]
pub struct App(Arc<Inner>);

pub(crate) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}

pub(crate) fn random_text() -> String {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("the system can give random numbers");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl App {
    /// Must be called inside a tokio runtime.
    pub fn open(folder: &Path, vault: Box<dyn Vault>) -> Result<Self, Failure> {
        for name in ["models", "photos", "work"] {
            fs::create_dir_all(folder.join(name))?;
        }
        // Left over when the program was killed while slicing.
        for entry in fs::read_dir(folder.join("work"))?.flatten() {
            let _ = fs::remove_dir_all(entry.path());
        }
        let store = Store::open(&folder.join("buse.db"))?;
        let spools = store.all::<Spool>(Table::Spools)?;
        let job = store.all::<Job>(Table::Prints)?.pop();
        let state = State {
            preferences: store.fact("preferences")?.unwrap_or_default(),
            search: None,
            searching: false,
            connection: None,
            engine: Engine::find(folder, store.fact("engine")?.flatten()),
            spools: spools
                .into_iter()
                .map(|(id, spool)| Spool { id, ..spool })
                .collect(),
            mounted: store.fact("mounted")?.flatten(),
            workspace: store.fact("workspace")?.unwrap_or_default(),
            previous: None,
            file: None,
            models: HashMap::new(),
            slicing: Slicing::default(),
            gate: None,
            launch: None,
            launching: None,
            job: job
                .map(|(id, job)| Job { id, ..job })
                .filter(|job| job.status == Status::Running && !job.simulated),
            asked: None,
            camera_error: None,
        };
        let app = Self(Arc::new(Inner {
            folder: folder.to_owned(),
            store,
            vault,
            state: Mutex::new(state),
            revision: watch::Sender::new(0),
            watching: watch::Sender::new(false),
            picture: watch::Sender::new(None),
        }));
        app.drop_unused_models()?;
        app.connect_saved()?;
        tokio::spawn(app.clone().run_camera());
        Ok(app)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap()
    }

    fn store(&self) -> &Store {
        &self.0.store
    }

    /// Tells the window to look again.
    fn changed(&self) {
        self.0.revision.send_modify(|revision| *revision += 1);
    }

    /// Moves each time something shown in the window changes.
    pub fn revisions(&self) -> watch::Receiver<u64> {
        self.0.revision.subscribe()
    }

    /// Carries out a request. Only [`Request::Check`] and [`Request::CheckUpdate`] return text.
    pub async fn handle(&self, request: Request) -> Result<Option<String>, Failure> {
        let result = self.dispatch(request).await;
        self.changed();
        result
    }

    async fn dispatch(&self, request: Request) -> Result<Option<String>, Failure> {
        match request {
            Request::Search => self.search(),
            Request::Connect { host, serial, code } => self.connect(&host, &serial, &code)?,
            Request::Demo => self.start_demo().await?,
            Request::Reconnect => self.connect_saved()?,
            Request::Disconnect => self.disconnect()?,
            Request::Watch { on } => {
                self.0.watching.send_replace(on);
            }
            Request::Light { on } => self.light(on).await?,

            Request::InstallEngine => self.install_engine(),
            Request::CancelInstall => self.cancel_install(),
            Request::ChooseEngine { path } => self.choose_engine(path)?,

            Request::SaveSpool { spool } => self.save_spool(spool)?,
            Request::RemoveSpool { id } => self.remove_spool(id)?,
            Request::Mount { id } => self.mount(id)?,
            Request::Flowing { yes } => self.flowing(yes)?,
            Request::Declare => self.declare().await?,

            Request::Import { path, replace } => self.import(&path, replace, None).await?,
            Request::ChoosePlate { index } => self.choose_plate(index)?,
            Request::Move { id, transform } => self.move_item(id, transform)?,
            Request::Duplicate { id } => self.duplicate(id)?,
            Request::Remove { id } => self.edit(|workspace| {
                workspace.items.retain(|item| item.id != id);
                true
            })?,
            Request::Clear => self.replace_workspace(Workspace::default())?,
            Request::Restore => self.restore()?,

            Request::SetQuality { quality } => self.edit(|workspace| {
                workspace.set_quality(quality);
                true
            })?,
            Request::SetHold { hold } => self.edit(|workspace| {
                workspace.hold = hold;
                true
            })?,
            Request::SetSetting { key, value } => {
                self.edit(|workspace| workspace.set(&key, value))?;
            }
            Request::Slice => self.slice()?,
            Request::CancelSlice => self.cancel_slice(),

            Request::Check => return self.open_gate().map(Some),
            Request::LeaveCheck => self.state().gate = None,
            Request::Print { ticket, answers } => self.print(&ticket, answers)?,
            Request::CancelLaunch => self.cancel_launch(),
            Request::DismissLaunch => self.dismiss_launch(),
            Request::Pause => self.pause().await?,
            Request::Resume => self.resume().await?,
            Request::Stop => self.stop().await?,
            Request::DismissAsked => self.state().asked = None,
            Request::Sticks => self.sticks()?,

            Request::Judge {
                id,
                verdict,
                reason,
            } => self.judge(id, verdict, &reason)?,
            Request::Again { id } => self.again(id)?,
            Request::Forget { id } => self.forget(id)?,
            Request::DismissJob => self.dismiss_job(),

            Request::SetPreferences { preferences } => {
                self.store().set_fact("preferences", &preferences)?;
                self.state().preferences = preferences;
            }
            Request::CheckUpdate => return crate::update::latest().await,
        }
        Ok(None)
    }

    // History

    pub(crate) fn jobs(&self) -> Result<Vec<Job>, Failure> {
        let jobs = self.store().all::<Job>(Table::Prints)?;
        Ok(jobs
            .into_iter()
            .map(|(id, job)| Job { id, ..job })
            .collect())
    }

    fn find_job(&self, id: i64) -> Result<Job, Failure> {
        let mut jobs = self.jobs()?.into_iter();
        jobs.find(|job| job.id == id).ok_or(Failure::Invalid)
    }

    fn judge(&self, id: i64, verdict: Option<Verdict>, reason: &str) -> Result<(), Failure> {
        let mut job = self.find_job(id)?;
        job.verdict = verdict;
        job.reason = reason.trim().chars().take(300).collect();
        self.store().put(Table::Prints, Some(id), &job)?;
        if let Some(shown) = self.state().job.as_mut().filter(|shown| shown.id == id) {
            shown.verdict = job.verdict;
            shown.reason = job.reason;
        }
        Ok(())
    }

    /// Puts an old print back on the plate. It goes through slicing and every check again.
    fn again(&self, id: i64) -> Result<(), Failure> {
        let job = self.find_job(id)?;
        self.replace_workspace(job.workspace)?;
        self.dismiss_job();
        self.state().asked = Some(Asked::Prepare);
        // Without an engine or a spool, the window says what is missing.
        let _ = self.slice();
        Ok(())
    }

    fn forget(&self, id: i64) -> Result<(), Failure> {
        let job = self.find_job(id)?;
        if job.status == Status::Running {
            return Err(Failure::Invalid);
        }
        self.store().remove(Table::Prints, id)?;
        if job.photo {
            fs::remove_file(self.photo_path(id))?;
        }
        Ok(())
    }

    fn photo_path(&self, id: i64) -> PathBuf {
        self.0.folder.join("photos").join(format!("{id}.jpg"))
    }

    /// The last picture of a print.
    pub fn photo(&self, id: i64) -> Option<Vec<u8>> {
        fs::read(self.photo_path(id)).ok()
    }

    // Calls from outside

    pub(crate) fn log(&self, source: &str, tool: &str, result: &str) -> Result<(), Failure> {
        self.store().log(&Call {
            at: now(),
            source: source.to_owned(),
            tool: tool.to_owned(),
            result: result.to_owned(),
        })?;
        self.changed();
        Ok(())
    }

    pub(crate) fn preferences(&self) -> Preferences {
        self.state().preferences.clone()
    }

    pub(crate) fn ask(&self, asked: Asked) {
        self.state().asked = Some(asked);
        self.changed();
    }

    pub(crate) fn open_source(
        &self,
        path: &Path,
        source: Source,
    ) -> impl Future<Output = Result<(), Failure>> {
        let (app, path) = (self.clone(), path.to_owned());
        async move {
            app.import(&path, true, Some(source.checked())).await?;
            app.ask(Asked::Prepare);
            Ok(())
        }
    }
}
