//! Listens for the messages printers broadcast on the local network.
//!
//! Anybody on the network can send one, so its content is only a hint. The printer proves who it
//! is with its certificate (see [`crate::tls`]).

use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::time::{Instant, timeout_at};

pub const PORTS: [u16; 2] = [2021, 1990];
/// Printers are said to announce themselves every five seconds, on one port then the other.
pub const LISTEN_FOR: Duration = Duration::from_secs(11);
/// Once a printer was heard, others get this long to show up.
const GRACE: Duration = Duration::from_secs(3);
const MULTICAST_GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
const DEVICE_TYPE: &str = "urn:bambulab-com:device:3dprinter";
const MAX_PRINTERS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Announcement {
    pub serial: String,
    pub host: Ipv4Addr,
    /// The raw model code. `N1` is the A1 mini.
    pub model: Option<String>,
    pub name: Option<String>,
}

pub fn parse_announcement(message: &str) -> Option<Announcement> {
    if !message.starts_with("NOTIFY ") || !message.contains(DEVICE_TYPE) {
        return None;
    }
    let field = |wanted: &str| {
        message.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case(wanted)
                .then(|| value.trim())
        })
    };
    let location = field("location")?;
    let host = location
        .strip_prefix("http://")
        .unwrap_or(location)
        .parse()
        .ok()
        .filter(is_local)?;
    let serial = field("usn").filter(|serial| is_serial(serial))?.to_owned();
    Some(Announcement {
        serial,
        host,
        model: field("devmodel.bambu.com").and_then(printable),
        name: field("devname.bambu.com").and_then(printable),
    })
}

/// A name from the network ends up in the terminal: no control characters, and not too long.
fn printable(text: &str) -> Option<String> {
    let text: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_.()'".contains(*c))
        .take(40)
        .collect();
    (!text.is_empty()).then_some(text)
}

pub fn is_serial(text: &str) -> bool {
    (8..=32).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// A printer is never at a public address.
pub fn is_local(host: &Ipv4Addr) -> bool {
    let [a, b, ..] = host.octets();
    host.is_private() || host.is_link_local() || (a == 100 && (64..128).contains(&b))
}

/// Returns every printer heard before the time is up. Fails only if no port could be opened.
pub async fn listen(listen_for: Duration) -> io::Result<Vec<Announcement>> {
    let (first, second) = match (open(PORTS[0]), open(PORTS[1])) {
        (Err(error), Err(_)) => return Err(error),
        (first, second) => (first.ok(), second.ok()),
    };
    let mut deadline = Instant::now() + listen_for;
    let mut heard = BTreeMap::new();
    loop {
        let message = tokio::select! {
            message = receive(first.as_ref()) => message,
            message = receive(second.as_ref()) => message,
            _ = tokio::time::sleep_until(deadline) => break,
        };
        let Some(found) = message.as_deref().and_then(parse_announcement) else {
            continue;
        };
        if heard.is_empty() {
            deadline = deadline.min(Instant::now() + GRACE);
        }
        if heard.len() < MAX_PRINTERS {
            heard.insert(found.serial.clone(), found);
        }
    }
    Ok(heard.into_values().collect())
}

async fn receive(socket: Option<&UdpSocket>) -> Option<String> {
    let Some(socket) = socket else {
        return std::future::pending().await;
    };
    let mut buffer = [0; 4096];
    match socket.recv_from(&mut buffer).await {
        Ok((size, _)) => Some(String::from_utf8_lossy(&buffer[..size]).into_owned()),
        Err(_) => {
            // Windows reports an oversized datagram as an error: skip it without spinning.
            let _ = timeout_at(
                Instant::now() + Duration::from_millis(50),
                std::future::pending::<()>(),
            )
            .await;
            None
        }
    }
}

fn open(port: u16) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // Other printing software may be listening on the same port.
    socket.set_reuse_address(true)?;
    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
    // Broadcasts still arrive when the group cannot be joined.
    let _ = socket.join_multicast_v4(&MULTICAST_GROUP, &Ipv4Addr::UNSPECIFIED);
    UdpSocket::from_std(socket.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(location: &str, serial: &str) -> String {
        format!(
            "NOTIFY * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nLocation: {location}\r\n\
             NT: urn:bambulab-com:device:3dprinter:1\r\nUSN: {serial}\r\n\
             DevModel.bambu.com: N1\r\nDevName.bambu.com: Atelier\x1b[31m\r\n\r\n"
        )
    }

    #[test]
    fn reads_an_announcement() {
        let found = parse_announcement(&message("192.168.1.20", "0300TESTSERIAL1")).unwrap();
        assert_eq!(found.host, Ipv4Addr::new(192, 168, 1, 20));
        assert_eq!(found.serial, "0300TESTSERIAL1");
        assert_eq!(found.model.as_deref(), Some("N1"));
        assert_eq!(found.name.as_deref(), Some("Atelier31m"));
    }

    #[test]
    fn ignores_public_addresses_and_malformed_serials() {
        for (location, serial) in [
            ("8.8.8.8", "0300TESTSERIAL1"),
            ("printer.local", "0300TESTSERIAL1"),
            ("192.168.1.20", "short"),
            ("192.168.1.20", "0300/../../../1"),
        ] {
            assert_eq!(parse_announcement(&message(location, serial)), None);
        }
        assert_eq!(parse_announcement("M-SEARCH * HTTP/1.1\r\n\r\n"), None);
    }
}
