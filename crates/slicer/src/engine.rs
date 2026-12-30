//! Finds OrcaSlicer, or downloads the one version Buse is tested with.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest as _, Sha256};
use tokio::io::AsyncWriteExt as _;

pub const VERSION: &str = "2.5.5";
const RELEASES: &str = "https://github.com/OrcaSlicer/OrcaSlicer/releases/download/v2.5.5/";

struct Package {
    file: &'static str,
    size: u64,
    /// Computed on 30 December 2026 from the file on the official releases page.
    sha256: &'static str,
    /// The program, once unpacked.
    program: &'static str,
}

#[cfg(all(windows, target_arch = "x86_64"))]
const PACKAGE: Option<Package> = Some(Package {
    file: "OrcaSlicer_Windows_V2.5.5_x64_portable.zip",
    size: 203_976_133,
    sha256: "19c4abb7d29fc779bdd40c5cd3c2e2ec4b9f02dec4ca3f14325f6677e58a4a3e",
    program: "orca-slicer.exe",
});
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const PACKAGE: Option<Package> = Some(Package {
    file: "OrcaSlicer_Linux_AppImage_Ubuntu2404_V2.5.5.AppImage",
    size: 202_275_320,
    sha256: "9b54233d2d9bea7f670a5a80db4b4c27c8368e9f07950832caf476ea811586d6",
    program: "squashfs-root/AppRun",
});
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
const PACKAGE: Option<Package> = None;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum InstallError {
    /// No package is known for this system: install OrcaSlicer, then point Buse at it.
    NotAvailable,
    Download {
        detail: String,
    },
    /// The file is not the expected one. It was deleted.
    Altered,
    Unpack {
        detail: String,
    },
}

fn download_error(error: &dyn std::error::Error) -> InstallError {
    let detail = match error.source() {
        Some(source) => format!("{error}: {source}"),
        None => error.to_string(),
    };
    InstallError::Download { detail }
}

fn unpack_error(error: impl ToString) -> InstallError {
    InstallError::Unpack {
        detail: error.to_string(),
    }
}

/// Size of the download, in bytes.
pub fn download_size() -> Option<u64> {
    PACKAGE.map(|package| package.size)
}

/// The version Buse installed in `folder`, if any.
pub fn installed(folder: &Path) -> Option<PathBuf> {
    let program = folder.join(VERSION).join(PACKAGE?.program);
    program.is_file().then_some(program)
}

/// An OrcaSlicer the user installed. Its version is not known.
pub fn existing() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = if cfg!(windows) {
        ["ProgramFiles", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(|folder| {
                Path::new(&folder)
                    .join("OrcaSlicer")
                    .join("orca-slicer.exe")
            })
            .collect()
    } else if cfg!(target_os = "macos") {
        vec!["/Applications/OrcaSlicer.app/Contents/MacOS/OrcaSlicer".into()]
    } else {
        ["/usr/bin/orca-slicer", "/usr/local/bin/orca-slicer"]
            .map(PathBuf::from)
            .into()
    };
    candidates.into_iter().find(|path| path.is_file())
}

/// Downloads, verifies and unpacks OrcaSlicer into `folder`. Dropping the future cancels it.
pub async fn install(
    folder: &Path,
    mut progress: impl FnMut(u64),
) -> Result<PathBuf, InstallError> {
    let package = PACKAGE.ok_or(InstallError::NotAvailable)?;
    fs::create_dir_all(folder).map_err(unpack_error)?;
    // Everything happens in a folder that disappears if anything goes wrong.
    let work = tempfile::Builder::new()
        .prefix("download-")
        .tempdir_in(folder)
        .map_err(unpack_error)?;
    let archive = work.path().join(package.file);
    download(&package, &archive, &mut progress).await?;

    let unpacked = work.path().join("unpacked");
    let target = folder.join(VERSION);
    tokio::task::spawn_blocking(move || {
        if !matches_hash(&archive, package.sha256).map_err(unpack_error)? {
            return Err(InstallError::Altered);
        }
        fs::create_dir(&unpacked).map_err(unpack_error)?;
        unpack(&archive, &unpacked).map_err(unpack_error)?;
        if target.exists() {
            fs::remove_dir_all(&target).map_err(unpack_error)?;
        }
        fs::rename(&unpacked, &target).map_err(unpack_error)?;
        drop(work);
        Ok(target.join(package.program))
    })
    .await
    .map_err(unpack_error)?
}

/// Chooses the cryptography library for HTTPS. Can be called again safely.
pub fn use_ring() {
    // Same choice as buse-printer. See docs/decisions.md.
    #[expect(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    // An error means one is already chosen.
    let _ = provider.install_default();
}

async fn download(
    package: &Package,
    path: &Path,
    progress: &mut impl FnMut(u64),
) -> Result<(), InstallError> {
    use_ring();
    let client = reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| download_error(&error))?;
    let request = client.get(format!("{RELEASES}{}", package.file)).send();
    let mut response = request
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| download_error(&error))?;
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|error| download_error(&error))?;
    let mut received = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| download_error(&error))?
    {
        received += chunk.len() as u64;
        if received > package.size {
            return Err(InstallError::Altered);
        }
        file.write_all(&chunk)
            .await
            .map_err(|error| download_error(&error))?;
        progress(received);
    }
    file.flush().await.map_err(|error| download_error(&error))
}

fn matches_hash(path: &Path, expected: &str) -> io::Result<bool> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(digest == expected)
}

#[cfg(target_os = "linux")]
fn unpack(archive: &Path, folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    fs::set_permissions(archive, fs::Permissions::from_mode(0o700))?;
    // An AppImage unpacks itself. Its hash was checked just before.
    let output = std::process::Command::new(archive)
        .arg("--appimage-extract")
        .current_dir(folder)
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }
}

#[cfg(not(target_os = "linux"))]
fn unpack(archive: &Path, folder: &Path) -> io::Result<()> {
    let mut archive = zip::ZipArchive::new(File::open(archive)?)?;
    // Refuses entries that would land outside the folder.
    archive.extract(folder)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_is_noticed() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file");
        fs::write(&path, "abc").unwrap();
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(matches_hash(&path, expected).unwrap());
        fs::write(&path, "abd").unwrap();
        assert!(!matches_hash(&path, expected).unwrap());
    }
}
