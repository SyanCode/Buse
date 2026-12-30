//! Slices one file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tokio::process::Command;

use crate::result::{self, Sliced};
use crate::settings::{self, Material, Overrides, PLATE, Quality};

const TIMEOUT: Duration = Duration::from_secs(15 * 60);
const MAX_LOG: usize = 200_000;
const OUTPUT: &str = "print.gcode.3mf";
/// `--strict` stops with this code when the only complaint is a warning.
const WARNING: i8 = -100;

#[derive(Clone, Debug)]
pub struct Job {
    /// Already placed: Buse decides where the part goes, not the slicer.
    pub model: PathBuf,
    pub material: Material,
    pub nozzle: Option<u16>,
    pub quality: Quality,
    pub overrides: Overrides,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum SliceError {
    /// This setting has a value Buse does not accept.
    Setting {
        key: String,
    },
    /// OrcaSlicer could not be started.
    Engine {
        log: String,
    },
    /// Outside the plate, or too high.
    TooBig,
    Unreadable {
        log: String,
    },
    TimedOut,
    Failed {
        code: Option<i8>,
        log: String,
    },
}

impl From<io::Error> for SliceError {
    fn from(error: io::Error) -> Self {
        Self::Engine {
            log: error.to_string(),
        }
    }
}

/// Slices into `folder`, which must be empty. Dropping the future stops OrcaSlicer.
pub async fn slice(engine: &Path, job: &Job, folder: &Path) -> Result<Sliced, SliceError> {
    let files = settings::files(job.quality, job.material, job.nozzle, &job.overrides)
        .map_err(|key| SliceError::Setting { key })?;
    fs::write(folder.join("machine.json"), files.machine)?;
    fs::write(folder.join("process.json"), files.process)?;
    fs::write(folder.join("filament.json"), files.filament)?;

    let strict = run(engine, job, folder, true).await?;
    let overhangs = strict.0 == Some(WARNING);
    let (code, log) = if overhangs {
        run(engine, job, folder, false).await?
    } else {
        strict
    };
    match code {
        Some(0) => {}
        Some(-50) => return Err(SliceError::TooBig),
        Some(-6) => return Err(SliceError::Unreadable { log }),
        code => return Err(SliceError::Failed { code, log }),
    }
    let folder = folder.to_owned();
    tokio::task::spawn_blocking(move || {
        result::read(&folder, &output(&folder), overhangs)
            .ok_or(SliceError::Failed { code: None, log })
    })
    .await
    .map_err(|error| SliceError::Failed {
        code: None,
        log: error.to_string(),
    })?
}

/// Where [`slice`] leaves the file to print.
pub fn output(folder: &Path) -> PathBuf {
    folder.join(OUTPUT)
}

async fn run(
    engine: &Path,
    job: &Job,
    folder: &Path,
    strict: bool,
) -> Result<(Option<i8>, String), SliceError> {
    let mut command = Command::new(engine);
    command
        .args(["--slice", "0", "--arrange", "0", "--orient", "0"])
        .args(["--load-settings", "process.json;machine.json"])
        .args(["--load-filaments", "filament.json"])
        .args(["--curr-bed-type", PLATE])
        .arg("--export-statistics")
        .args(["--datadir", "data"])
        .args(["--outputdir", ".", "--export-3mf", OUTPUT])
        .args(strict.then_some("--strict"))
        .arg(&job.model)
        .current_dir(folder)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let finished = tokio::time::timeout(TIMEOUT, command.output()).await;
    let output = finished.map_err(|_| SliceError::TimedOut)??;
    let mut log = String::from_utf8_lossy(&output.stdout).into_owned();
    log.push_str(&String::from_utf8_lossy(&output.stderr));
    if let Some((start, _)) = log.char_indices().rev().nth(MAX_LOG) {
        log.drain(..start);
    }
    // Unix keeps the lowest byte of a negative code. Windows keeps all of it.
    let code = output.status.code().map(|code| code as u8 as i8);
    Ok((code, log))
}
