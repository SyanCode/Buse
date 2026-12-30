//! The connection to the printer, and everything that makes it move.

use std::fs;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use buse_printer::access_code::AccessCode;
use buse_printer::camera::{self, Camera};
use buse_printer::command::{Command, Outcome};
use buse_printer::discovery::{self, is_local, is_serial};
use buse_printer::files;
use buse_printer::session::{Link, Session, Update};
use buse_printer::state::Phase;
use buse_printer::tls::{PrinterTls, bambu_lab_roots};
use buse_printer::{Ports, Target};
use buse_simulator::{Options, Simulator};
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};

use super::prepare::Ready;
use super::{Answers, App, Failure, State, now, random_text};
use crate::checks::{self, Check, Facts, Level, Subject};
use crate::job::{Job, Status, Step};
use crate::spool::Spool;
use crate::store::Table;

/// How long a verified list can be used to start a print.
const TICKET_LIFE: Duration = Duration::from_secs(15 * 60);
/// A picture younger than this is good enough, without opening the camera again.
const FRESH_PICTURE: i64 = 3_000;
/// A print the printer never mentions, this long after the start, is not waited for any more.
const NEVER_TAKEN: i64 = 5 * 60 * 1000;
const CAMERA_RETRY: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Known {
    pub serial: String,
    pub host: Ipv4Addr,
}

pub(super) struct Connection {
    pub printer: Known,
    pub simulator: Option<Arc<Simulator>>,
    pub session: Arc<Session>,
    pub update: Update,
    /// When the last message arrived, in milliseconds since 1970.
    pub heard_at: Option<i64>,
    ports: Ports,
    tls: PrinterTls,
    code: AccessCode,
    /// Saved once the printer accepts it.
    unsaved_code: Option<String>,
    monitor: JoinHandle<()>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.monitor.abort();
    }
}

impl Connection {
    fn target(&self) -> Target {
        Target {
            host: self.printer.host,
            serial: self.printer.serial.clone(),
            ports: self.ports,
        }
    }
}

#[derive(Clone)]
pub(super) struct Picture {
    pub at: i64,
    pub jpeg: Arc<Vec<u8>>,
}

/// Proof that the list was shown, for one file, one spool and one printer. Used once.
pub(super) struct Gate {
    ticket: String,
    until: Instant,
    hash: String,
    spool: i64,
    serial: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub(super) enum Launch {
    Sending {
        sent: usize,
        total: usize,
    },
    /// The file is there, the start command is on its way.
    Starting,
    /// The file could not be sent. Nothing was started.
    NotSent {
        detail: String,
    },
    /// Something changed while the file was being sent. Nothing was started.
    Changed,
    Refused {
        code: Option<String>,
    },
    /// No answer to the start command. Buse never sends it twice.
    Unconfirmed,
}

impl State {
    pub(super) fn checks(&self) -> Option<Vec<Check>> {
        let Ready { sliced, .. } = self.slicing.ready.as_ref()?;
        let connection = self.connection.as_ref();
        let mounted = self.mounted.unwrap_or_default();
        Some(checks::list(&Facts {
            online: connection.is_some_and(|known| known.update.link == Link::Online),
            state: connection.and_then(|known| known.update.state.as_ref()),
            sliced,
            spool: self.spool(),
            fits: self.workspace.fits(),
            right_spool: mounted.right,
            flowing: mounted.flowing,
        }))
    }
}

fn check_outcome(outcome: Outcome) -> Result<(), Failure> {
    match outcome {
        Outcome::Accepted => Ok(()),
        Outcome::Refused { code } => Err(Failure::Refused { code }),
        Outcome::Unconfirmed => Err(Failure::Unconfirmed),
        Outcome::NotConnected => Err(Failure::NotConnected),
    }
}

impl App {
    // Connection

    pub(super) fn search(&self) {
        let mut state = self.state();
        if state.searching {
            return;
        }
        state.searching = true;
        let app = self.clone();
        tokio::spawn(async move {
            let found = discovery::listen(discovery::LISTEN_FOR).await;
            let mut state = app.state();
            state.searching = false;
            state.search = Some(found.unwrap_or_default());
            drop(state);
            app.changed();
        });
    }

    pub(super) fn connect(&self, host: &str, serial: &str, code: &str) -> Result<(), Failure> {
        let host: Ipv4Addr = host.trim().parse().map_err(|_| Failure::Invalid)?;
        let serial = serial.trim().to_ascii_uppercase();
        let access = AccessCode::parse(code.trim()).ok_or(Failure::Invalid)?;
        if !is_local(&host) || !is_serial(&serial) {
            return Err(Failure::Invalid);
        }
        let tls = PrinterTls::new(&serial, bambu_lab_roots());
        let unsaved = Some(code.trim().to_owned());
        self.open_session(
            Known { serial, host },
            Ports::default(),
            tls,
            access,
            unsaved,
            None,
        );
        Ok(())
    }

    /// Connects to the printer used last time, if any.
    pub(super) fn connect_saved(&self) -> Result<(), Failure> {
        let Some(printer) = self.store().fact::<Known>("printer")? else {
            return Ok(());
        };
        let Some(code) = self.0.vault.get(&printer.serial) else {
            return Ok(());
        };
        let tls = PrinterTls::new(&printer.serial, bambu_lab_roots());
        self.open_session(printer, Ports::default(), tls, code, None, None);
        Ok(())
    }

    pub(super) async fn start_demo(&self) -> Result<(), Failure> {
        let simulator = Simulator::start(Options::default()).await?;
        self.connect_simulator(simulator)
    }

    /// Connects to a simulator running in this program.
    pub fn connect_simulator(&self, simulator: Simulator) -> Result<(), Failure> {
        let options = simulator.options();
        let printer = Known {
            serial: options.serial.clone(),
            host: Ipv4Addr::LOCALHOST,
        };
        let ports = Ports {
            mqtt: simulator.mqtt_port,
            camera: simulator.camera_port,
            files: simulator.files_port,
        };
        let tls = PrinterTls::new(&printer.serial, simulator.roots());
        let code = AccessCode::parse(&options.code).ok_or(Failure::Invalid)?;
        self.open_session(printer, ports, tls, code, None, Some(Arc::new(simulator)));
        Ok(())
    }

    fn open_session(
        &self,
        printer: Known,
        ports: Ports,
        tls: PrinterTls,
        code: AccessCode,
        unsaved_code: Option<String>,
        simulator: Option<Arc<Simulator>>,
    ) {
        let target = Target {
            host: printer.host,
            serial: printer.serial.clone(),
            ports,
        };
        let session = Arc::new(Session::start(target, tls.clone(), code.clone()));
        let mut updates = session.updates();
        let update = updates.borrow_and_update().clone();
        let app = self.clone();
        let monitor = tokio::spawn(async move {
            while updates.changed().await.is_ok() {
                let update = updates.borrow_and_update().clone();
                app.follow(update);
            }
        });
        self.0.picture.send_replace(None);
        let mut state = self.state();
        state.gate = None;
        state.connection = Some(Connection {
            printer,
            simulator,
            session,
            update,
            heard_at: None,
            ports,
            tls,
            code,
            unsaved_code,
            monitor,
        });
    }

    /// Forgets the printer and its code. In the simulator, goes back to the real printer.
    pub(super) fn disconnect(&self) -> Result<(), Failure> {
        let connection = {
            let mut state = self.state();
            state.gate = None;
            state.job = None;
            state.launch = None;
            state.connection.take()
        };
        self.0.picture.send_replace(None);
        let Some(connection) = connection else {
            return Ok(());
        };
        if connection.simulator.is_some() {
            return self.connect_saved();
        }
        self.0.vault.forget(&connection.printer.serial);
        self.store().set_fact("printer", &None::<Known>)?;
        Ok(())
    }

    fn follow(&self, update: Update) {
        let mut state = self.state();
        let Some(connection) = &mut state.connection else {
            return;
        };
        if update.link == Link::Online {
            if update.heard_at != connection.update.heard_at {
                connection.heard_at = Some(now());
            }
            let moved = connection.printer.host != update.host;
            connection.printer.host = update.host;
            let code = connection.unsaved_code.take();
            if connection.simulator.is_none() && (code.is_some() || moved) {
                let saved = code.map_or(Ok(()), |code| {
                    self.0.vault.set(&connection.printer.serial, &code)
                });
                // Without a vault, the code is asked again next time.
                if saved.is_ok() {
                    let _ = self.store().set_fact("printer", &connection.printer);
                }
            }
        }
        connection.update = update.clone();
        if let (Link::Online, Some(printer)) = (update.link, &update.state) {
            self.follow_job(&mut state, printer);
        }
        drop(state);
        self.changed();
    }

    fn follow_job(&self, state: &mut State, printer: &buse_printer::state::PrinterState) {
        let Some(job) = state
            .job
            .as_mut()
            .filter(|job| job.status == Status::Running)
        else {
            return;
        };
        let mut step = job.follow(printer);
        if step == Step::Nothing && !job.seen && now() - job.started > NEVER_TAKEN {
            step = Step::Ended(Status::Unknown);
        }
        if step == Step::Nothing {
            return;
        }
        let id = job.id;
        match step {
            Step::Ended(status) => {
                job.status = status;
                job.ended = Some(now());
                let (used, simulated, spool) = (job.used(), job.simulated, job.spool.id);
                if !simulated {
                    self.use_filament(&mut state.spools, spool, used);
                }
                self.photograph(id);
                state.asked = None;
            }
            Step::SecondLayer => self.photograph(id),
            Step::Moved | Step::Nothing => {}
        }
        if state.job.as_ref().is_some_and(|job| job.seen) {
            state.launch = None;
        }
        // A full disk must not stop the follow-up of a print.
        if let Some(job) = &state.job {
            let _ = self.store().put(Table::Prints, Some(id), job);
        }
    }

    fn use_filament(&self, spools: &mut [Spool], id: i64, grams: f64) {
        if let Some(spool) = spools.iter_mut().find(|spool| spool.id == id) {
            spool.remaining = (spool.remaining - grams).max(0.0);
            let _ = self.store().put(Table::Spools, Some(id), spool);
        }
    }

    // Camera

    /// Keeps the camera open only while the window shows it.
    pub(super) async fn run_camera(self) {
        let mut watching = self.0.watching.subscribe();
        loop {
            if watching.wait_for(|on| *on).await.is_err() {
                return;
            }
            let result = tokio::select! {
                result = self.stream() => result,
                _ = watching.wait_for(|on| !*on) => continue,
            };
            let error = result.err().map(|error| error.to_string());
            let previous = std::mem::replace(&mut self.state().camera_error, error.clone());
            if previous != error {
                self.changed();
            }
            sleep(CAMERA_RETRY).await;
        }
    }

    fn access(&self) -> Option<(Target, PrinterTls, AccessCode)> {
        let state = self.state();
        let connection = state.connection.as_ref()?;
        // Never hand the code to a printer that already refused it.
        let usable = !matches!(
            connection.update.link,
            Link::CodeRefused | Link::WrongPrinter
        );
        usable.then(|| {
            let (tls, code) = (connection.tls.clone(), connection.code.clone());
            (connection.target(), tls, code)
        })
    }

    async fn stream(&self) -> std::io::Result<()> {
        let Some((target, tls, code)) = self.access() else {
            return Ok(());
        };
        let mut camera = Camera::open(&target, &tls, &code).await?;
        loop {
            let jpeg = Arc::new(camera.next().await?);
            // The connection may have changed meanwhile.
            if self
                .access()
                .is_none_or(|(now, ..)| now.serial != target.serial)
            {
                return Ok(());
            }
            self.0
                .picture
                .send_replace(Some(Picture { at: now(), jpeg }));
            let had_error = self.state().camera_error.take().is_some();
            if had_error {
                self.changed();
            }
        }
    }

    /// The latest picture and when it was taken.
    pub fn picture(&self) -> Option<(i64, Arc<Vec<u8>>)> {
        let picture = self.0.picture.borrow();
        picture
            .as_ref()
            .map(|picture| (picture.at, Arc::clone(&picture.jpeg)))
    }

    /// Resolves each time a new picture arrives.
    pub fn pictures(&self) -> impl Future<Output = bool> + Send + 'static {
        let mut pictures = self.0.picture.subscribe();
        pictures.mark_unchanged();
        async move { pictures.changed().await.is_ok() }
    }

    /// A picture taken now.
    pub(crate) async fn take_picture(&self) -> Result<Arc<Vec<u8>>, Failure> {
        if let Some((at, jpeg)) = self.picture()
            && now() - at < FRESH_PICTURE
        {
            return Ok(jpeg);
        }
        let (target, tls, code) = self.access().ok_or(Failure::NotConnected)?;
        let picture = camera::take_picture(&target, &tls, &code).await;
        let jpeg = Arc::new(picture.map_err(|error| Failure::Camera {
            detail: error.to_string(),
        })?);
        let at = now();
        self.0.picture.send_replace(Some(Picture {
            at,
            jpeg: Arc::clone(&jpeg),
        }));
        Ok(jpeg)
    }

    fn photograph(&self, id: i64) {
        let app = self.clone();
        tokio::spawn(async move {
            // A print without a photo is still a print.
            let Ok(jpeg) = app.take_picture().await else {
                return;
            };
            if fs::write(app.photo_path(id), &*jpeg).is_err() {
                return;
            }
            let mut state = app.state();
            if let Some(job) = state.job.as_mut().filter(|job| job.id == id) {
                job.photo = true;
                let _ = app.store().put(Table::Prints, Some(id), job);
            }
            drop(state);
            app.changed();
        });
    }

    // Commands

    async fn send(&self, command: Command) -> Result<(), Failure> {
        let session = {
            let state = self.state();
            let connection = state.connection.as_ref().ok_or(Failure::NotConnected)?;
            Arc::clone(&connection.session)
        };
        check_outcome(session.send(command).await)
    }

    pub(crate) async fn light(&self, on: bool) -> Result<(), Failure> {
        self.send(Command::Light(on)).await
    }

    pub(crate) async fn pause(&self) -> Result<(), Failure> {
        self.send(Command::Pause).await
    }

    pub(crate) async fn resume(&self) -> Result<(), Failure> {
        self.send(Command::Resume).await
    }

    pub(super) async fn stop(&self) -> Result<(), Failure> {
        let id = {
            let mut state = self.state();
            state.asked = None;
            state.job.as_mut().map(|job| {
                job.stop_asked = true;
                job.id
            })
        };
        let result = self.send(Command::Stop).await;
        // A refused stop did not happen: a later failure would be a real one.
        if let (Err(Failure::Refused { .. } | Failure::NotConnected), Some(id)) = (&result, id)
            && let Some(job) = self.state().job.as_mut().filter(|job| job.id == id)
        {
            job.stop_asked = false;
        }
        result
    }

    /// Tells the printer which spool is mounted.
    pub(super) async fn declare(&self) -> Result<(), Failure> {
        let spool = self.state().spool().cloned().ok_or(Failure::Invalid)?;
        let heat = spool.material.heat();
        self.send(Command::DeclareSpool {
            material: spool.material.family().to_owned(),
            color: spool.color.clone(),
            profile: spool.material.printer_profile().to_owned(),
            nozzle_min: heat.nozzle_min,
            nozzle_max: heat.nozzle_max,
        })
        .await
    }

    pub(super) fn sticks(&self) -> Result<(), Failure> {
        let mut state = self.state();
        let job = state.job.as_mut().ok_or(Failure::Invalid)?;
        job.sticks = Some(true);
        self.store().put(Table::Prints, Some(job.id), job)?;
        Ok(())
    }

    // Starting a print

    pub(super) fn open_gate(&self) -> Result<String, Failure> {
        let mut state = self.state();
        let ready = state.slicing.ready.as_ref().ok_or(Failure::Invalid)?;
        let connection = state.connection.as_ref().ok_or(Failure::NotConnected)?;
        let ticket = random_text();
        state.gate = Some(Gate {
            ticket: ticket.clone(),
            until: Instant::now() + TICKET_LIFE,
            hash: ready.sliced.hash.clone(),
            spool: ready.spool,
            serial: connection.printer.serial.clone(),
        });
        state.asked = None;
        Ok(ticket)
    }

    /// The only way to start a print. The checks are made again here, whatever the window showed.
    pub(super) fn print(&self, ticket: &str, answers: Answers) -> Result<(), Failure> {
        let mut state = self.state();
        let gate = state.gate.take().ok_or(Failure::Expired)?;
        let same =
            gate.ticket == ticket
                && Instant::now() < gate.until
                && state.slicing.ready.as_ref().is_some_and(|ready| {
                    ready.sliced.hash == gate.hash && ready.spool == gate.spool
                })
                && state
                    .connection
                    .as_ref()
                    .is_some_and(|known| known.printer.serial == gate.serial)
                && state
                    .mounted
                    .is_some_and(|mounted| mounted.id == gate.spool);
        let busy = matches!(
            state.launch,
            Some(Launch::Sending { .. } | Launch::Starting | Launch::Unconfirmed)
        );
        if !same || busy {
            return Err(Failure::Expired);
        }
        let checks = state.checks().ok_or(Failure::Expired)?;
        if checks::blocked(&checks) {
            return Err(Failure::Blocked);
        }
        let answered = |check: &Check| match check.subject {
            Subject::EmptyPlate => answers.empty_plate,
            Subject::RightSpool => answers.right_spool,
            Subject::Flowing => answers.flowing,
            _ => false,
        };
        if !checks
            .iter()
            .filter(|check| check.level == Level::Ask)
            .all(answered)
        {
            return Err(Failure::NotAnswered);
        }
        let job = self.new_job(&state).ok_or(Failure::Expired)?;
        let app = self.clone();
        state.launch = Some(Launch::Sending { sent: 0, total: 1 });
        state.launching = Some(tokio::spawn(async move {
            let launch = app.launch(job).await;
            let mut state = app.state();
            // The printer may already be on it, whatever became of its answer.
            let taken = state.job.as_ref().is_some_and(|job| job.seen);
            state.launch = launch.filter(|_| !taken);
            drop(state);
            app.changed();
        }));
        drop(state);
        self.answer_spool(
            answers.right_spool.then_some(true),
            answers.flowing.then_some(true),
        )
    }

    fn new_job(&self, state: &State) -> Option<Job> {
        let ready = state.slicing.ready.as_ref()?;
        Some(Job {
            id: 0,
            title: state.workspace.title(),
            started: now(),
            ended: None,
            status: Status::Running,
            simulated: state.connection.as_ref()?.simulator.is_some(),
            spool: state.spool()?.clone(),
            quality: state.workspace.quality,
            seconds: ready.sliced.seconds,
            grams: ready.sliced.grams,
            layers: ready.sliced.layers.clone(),
            silhouette: ready.silhouette.clone(),
            workspace: state.workspace.clone(),
            last_layer: 0,
            seen: false,
            before: None,
            stop_asked: false,
            sticks: None,
            photo: false,
            verdict: None,
            reason: String::new(),
        })
    }

    /// Sends the file, checks everything once more, then starts. Returns what went wrong.
    async fn launch(&self, mut job: Job) -> Option<Launch> {
        let not_sent = |detail: String| Some(Launch::NotSent { detail });
        let Some((target, tls, code)) = self.access() else {
            return not_sent(String::new());
        };
        let (path, hash) = {
            let state = self.state();
            let ready = state.slicing.ready.as_ref()?;
            let path = buse_slicer::run::output(ready.folder.path());
            (path, ready.sliced.hash.clone())
        };
        let content = match fs::read(&path) {
            Ok(content) => content,
            Err(error) => return not_sent(error.to_string()),
        };
        if buse_slicer::result::hash(&content) != hash {
            return Some(Launch::Changed);
        }
        let file = format!("buse-{}.gcode.3mf", &hash[..12]);
        let total = content.len();
        let progress = |sent| {
            self.state().launch = Some(Launch::Sending { sent, total });
            self.changed();
        };
        if let Err(error) = files::upload(&target, &tls, &code, &file, &content, progress).await {
            return not_sent(error.to_string());
        }

        // Sending can take a minute: look at the printer and the choices again.
        let session = {
            let mut state = self.state();
            let same = state
                .slicing
                .ready
                .as_ref()
                .is_some_and(|r| r.sliced.hash == hash);
            let fine = state
                .checks()
                .is_some_and(|checks| !checks::blocked(&checks));
            if !same || !fine {
                return Some(Launch::Changed);
            }
            state.launch = Some(Launch::Starting);
            let connection = state.connection.as_ref()?;
            let printer = connection.update.state.as_ref();
            job.before = printer.map(|printer| (printer.phase.clone(), printer.job.clone()));
            job.started = now();
            Arc::clone(&connection.session)
        };
        self.changed();
        match self.store().put(Table::Prints, None, &job) {
            Ok(id) => job.id = id,
            Err(error) => return not_sent(error.to_string()),
        }
        let (id, title) = (job.id, job.title.clone());
        self.state().job = Some(job);
        let outcome = session.send(Command::Start { file, title }).await;
        match outcome {
            Outcome::Accepted => None,
            Outcome::Unconfirmed => Some(Launch::Unconfirmed),
            Outcome::Refused { .. } | Outcome::NotConnected => {
                self.state().job = None;
                let _ = self.store().remove(Table::Prints, id);
                Some(match outcome {
                    Outcome::Refused { code } => Launch::Refused { code },
                    _ => Launch::NotSent {
                        detail: String::new(),
                    },
                })
            }
        }
    }

    /// Possible while the file is being sent, not once the start command left.
    pub(super) fn cancel_launch(&self) {
        let mut state = self.state();
        if matches!(state.launch, Some(Launch::Sending { .. })) {
            if let Some(task) = state.launching.take() {
                task.abort();
            }
            state.launch = None;
        }
    }

    pub(super) fn dismiss_launch(&self) {
        let mut state = self.state();
        let unconfirmed = state.launch == Some(Launch::Unconfirmed);
        if matches!(
            state.launch,
            Some(Launch::Sending { .. } | Launch::Starting)
        ) {
            return;
        }
        state.launch = None;
        if unconfirmed && let Some(job) = state.job.take_if(|job| !job.seen) {
            let _ = self.store().remove(Table::Prints, job.id);
        }
    }

    pub(super) fn dismiss_job(&self) {
        let mut state = self.state();
        state.job.take_if(|job| job.status != Status::Running);
    }

    /// Whether the printer says it is working, on anything.
    pub(super) fn is_printing(state: &State) -> bool {
        let connection = state.connection.as_ref();
        let printer = connection.and_then(|known| known.update.state.as_ref());
        printer.is_some_and(|printer| {
            matches!(
                printer.phase,
                Phase::Preparing | Phase::Printing | Phase::Paused
            )
        })
    }

    /// The simulator behind this connection, so that tests can break it.
    pub fn simulator(&self) -> Option<Arc<Simulator>> {
        self.state().connection.as_ref()?.simulator.clone()
    }
}
