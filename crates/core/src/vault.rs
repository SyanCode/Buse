//! Where the access code is kept: the system's own vault, never a file.

use buse_printer::access_code::AccessCode;

pub trait Vault: Send + Sync {
    fn get(&self, serial: &str) -> Option<AccessCode>;
    fn set(&self, serial: &str, code: &str) -> Result<(), String>;
    fn forget(&self, serial: &str);
}

/// Windows Credential Manager, macOS Keychain or the Linux Secret Service.
pub struct SystemVault;

const SERVICE: &str = "Buse";

impl Vault for SystemVault {
    fn get(&self, serial: &str) -> Option<AccessCode> {
        let entry = keyring::Entry::new(SERVICE, serial).ok()?;
        AccessCode::parse(&entry.get_password().ok()?)
    }

    fn set(&self, serial: &str, code: &str) -> Result<(), String> {
        keyring::Entry::new(SERVICE, serial)
            .and_then(|entry| entry.set_password(code))
            .map_err(|error| error.to_string())
    }

    fn forget(&self, serial: &str) {
        // Nothing to do if it was not there.
        let _ = keyring::Entry::new(SERVICE, serial).and_then(|entry| entry.delete_credential());
    }
}

/// Forgets everything when the program ends. Used by tests.
#[derive(Default)]
pub struct MemoryVault(std::sync::Mutex<std::collections::HashMap<String, String>>);

impl Vault for MemoryVault {
    fn get(&self, serial: &str) -> Option<AccessCode> {
        AccessCode::parse(self.0.lock().unwrap().get(serial)?)
    }

    fn set(&self, serial: &str, code: &str) -> Result<(), String> {
        let mut codes = self.0.lock().unwrap();
        codes.insert(serial.to_owned(), code.to_owned());
        Ok(())
    }

    fn forget(&self, serial: &str) {
        self.0.lock().unwrap().remove(serial);
    }
}
