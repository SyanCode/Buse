//! Talks to the printer over the local network.
//!
//! Everything it can ask for is listed in [`status::ReadRequest`] and [`command::Command`]. This
//! crate only knows the protocol: whether a print may start is decided in `buse-core`.

pub mod access_code;
pub mod camera;
pub mod command;
pub mod discovery;
pub mod files;
pub mod probe;
pub mod redact;
pub mod session;
pub mod state;
pub mod status;
pub mod tls;

use std::net::Ipv4Addr;

/// The user name every printer expects on its local services.
pub(crate) const USER: &str = "bblp";

/// The local services of a printer.
#[derive(Clone, Copy, Debug)]
pub struct Ports {
    pub mqtt: u16,
    pub camera: u16,
    pub files: u16,
}

impl Default for Ports {
    fn default() -> Self {
        Self {
            mqtt: 8883,
            camera: 6000,
            files: 990,
        }
    }
}

/// Where a printer is, and who it has to prove to be.
#[derive(Clone, Debug)]
pub struct Target {
    pub host: Ipv4Addr,
    pub serial: String,
    pub ports: Ports,
}
