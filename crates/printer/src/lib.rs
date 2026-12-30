//! Talks to the printer over the local network.
//!
//! For now this crate can only read. The two MQTT requests it is able to send are listed in
//! [`status::ReadRequest`].

pub mod access_code;
pub mod camera;
pub mod discovery;
pub mod files;
pub mod probe;
pub mod redact;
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
