//! Tells the browsers of this computer which program the extension may start.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::json;

const NAME: &str = "io.github.syancode.buse";
/// Fixed by the `key` in the manifest of the extension.
const CHROMIUM_EXTENSION: &str = "chrome-extension://npbhaohocjpbbamgcbpemiaonhkbpckm/";
const FIREFOX_EXTENSION: &str = "buse@syancode.github.io";

/// A program installed next to this one.
pub fn helper(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::current_exe().ok()?.with_file_name(file);
    path.is_file().then_some(path)
}

#[derive(Clone, Copy)]
enum Family {
    Chromium,
    Firefox,
}

fn manifest(family: Family, program: &Path) -> String {
    let mut manifest = json!({
        "name": NAME,
        "description": "Opens a downloaded model in Buse",
        "path": program,
        "type": "stdio",
    });
    match family {
        Family::Chromium => manifest["allowed_origins"] = json!([CHROMIUM_EXTENSION]),
        Family::Firefox => manifest["allowed_extensions"] = json!([FIREFOX_EXTENSION]),
    }
    manifest.to_string()
}

fn missing_is_fine(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub fn link(folder: &Path, on: bool) -> io::Result<()> {
    let program = helper("buse-browser");
    for (family, place) in places(folder) {
        if on {
            let program = program.as_ref().ok_or(io::ErrorKind::NotFound)?;
            if let Some(parent) = place.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&place, manifest(family, program))?;
        } else {
            missing_is_fine(fs::remove_file(&place))?;
        }
    }
    #[cfg(windows)]
    registry::link(folder, on)?;
    Ok(())
}

pub fn is_linked(folder: &Path) -> bool {
    places(folder).iter().any(|(_, place)| place.exists())
}

/// Where each browser looks for the manifest. On Windows, the registry points to them.
#[cfg(windows)]
fn places(folder: &Path) -> Vec<(Family, PathBuf)> {
    vec![
        (Family::Chromium, folder.join("chromium.json")),
        (Family::Firefox, folder.join("firefox.json")),
    ]
}

#[cfg(not(windows))]
fn places(_folder: &Path) -> Vec<(Family, PathBuf)> {
    let Some(home) = std::env::home_dir() else {
        return Vec::new();
    };
    let file = format!("{NAME}.json");
    let (chromium, firefox): (&[_], _) = if cfg!(target_os = "macos") {
        let support = home.join("Library/Application Support");
        (
            &["Google/Chrome", "Microsoft Edge", "Chromium"].map(|name| support.join(name)),
            support.join("Mozilla/NativeMessagingHosts"),
        )
    } else {
        let config = home.join(".config");
        (
            &["google-chrome", "microsoft-edge", "chromium"].map(|name| config.join(name)),
            home.join(".mozilla/native-messaging-hosts"),
        )
    };
    let chromium = chromium.iter().map(|browser| {
        let place = browser.join("NativeMessagingHosts").join(&file);
        (Family::Chromium, place)
    });
    chromium
        .chain([(Family::Firefox, firefox.join(&file))])
        .collect()
}

#[cfg(windows)]
mod registry {
    use std::io;
    use std::path::Path;

    use windows_registry::CURRENT_USER;

    use super::{Family, NAME, places};

    fn keys(family: Family) -> &'static [&'static str] {
        match family {
            Family::Chromium => &[r"Software\Google\Chrome", r"Software\Microsoft\Edge"],
            Family::Firefox => &[r"Software\Mozilla"],
        }
    }

    pub fn link(folder: &Path, on: bool) -> io::Result<()> {
        for (family, place) in places(folder) {
            for browser in keys(family) {
                let key = format!(r"{browser}\NativeMessagingHosts\{NAME}");
                if on {
                    let place = place.to_string_lossy();
                    CURRENT_USER.create(key)?.set_string("", &*place)?;
                } else if CURRENT_USER.open(&key).is_ok() {
                    CURRENT_USER.remove_tree(key)?;
                }
            }
        }
        Ok(())
    }
}
