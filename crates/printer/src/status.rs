//! Reads the printer's state over MQTT.

use std::fmt;
use std::time::Duration;

use rumqttc::{
    AsyncClient, ConnectReturnCode, ConnectionError, Event, MqttOptions, Packet, QoS,
    TlsConfiguration, Transport,
};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

use crate::access_code::AccessCode;
use crate::tls::PrinterTls;
use crate::{Target, USER};

/// A full report is far larger than the client's default limit of 10 KB.
pub(crate) const MAX_MESSAGE: usize = 1024 * 1024;

/// Everything this program can ask a printer. Neither request changes anything on the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadRequest {
    Version,
    FullState,
}

impl ReadRequest {
    pub const ALL: [Self; 2] = [Self::Version, Self::FullState];

    pub fn payload(self) -> Value {
        match self {
            Self::Version => json!({ "info": { "sequence_id": "0", "command": "get_version" } }),
            Self::FullState => json!({
                "pushing": {
                    "sequence_id": "1", "command": "pushall", "version": 1, "push_target": 1
                }
            }),
        }
    }
}

#[derive(Debug)]
pub enum StatusError {
    CodeRefused,
    Connection(String),
}

impl fmt::Display for StatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CodeRefused => f.write_str("l'imprimante a refusé le code d'accès"),
            Self::Connection(detail) => write!(f, "connexion MQTT interrompue : {detail}"),
        }
    }
}

impl From<ConnectionError> for StatusError {
    fn from(error: ConnectionError) -> Self {
        match error {
            ConnectionError::ConnectionRefused(
                ConnectReturnCode::BadUserNamePassword | ConnectReturnCode::NotAuthorized,
            ) => Self::CodeRefused,
            other => Self::Connection(other.to_string()),
        }
    }
}

/// Connects once, sends each [`ReadRequest`] once, and forwards every message received until the
/// time is up. A lost connection is reported, not reopened, so nothing is ever asked twice.
pub async fn record(
    target: &Target,
    tls: &PrinterTls,
    code: &AccessCode,
    listen_for: Duration,
    messages: mpsc::UnboundedSender<Value>,
) -> Result<(), StatusError> {
    let deadline = Instant::now() + listen_for;
    let id = format!("buse-{}", std::process::id());
    let mut options = MqttOptions::new(id, target.host.to_string(), target.ports.mqtt);
    options.set_credentials(USER, code.expose());
    options.set_keep_alive(Duration::from_secs(20));
    options.set_max_packet_size(MAX_MESSAGE, MAX_MESSAGE);
    options.set_transport(Transport::tls_with_config(TlsConfiguration::Rustls(
        tls.config(),
    )));
    let (client, mut events) = AsyncClient::new(options, 8);
    client
        .subscribe(format!("device/{}/report", target.serial), QoS::AtMostOnce)
        .await
        .map_err(|error| StatusError::Connection(error.to_string()))?;

    while let Ok(event) = timeout_at(deadline, events.poll()).await {
        match event? {
            Event::Incoming(Packet::SubAck(_)) => {
                for request in ReadRequest::ALL {
                    let topic = format!("device/{}/request", target.serial);
                    let payload = request.payload().to_string();
                    client
                        .publish(topic, QoS::AtMostOnce, false, payload)
                        .await
                        .map_err(|error| StatusError::Connection(error.to_string()))?;
                }
            }
            Event::Incoming(Packet::Publish(message)) => {
                if let Ok(message) = serde_json::from_slice(&message.payload) {
                    let _ = messages.send(message);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeveloperMode {
    LooksOn,
    LooksOff,
    Unknown,
}

/// The few values the probe shows. What the printer did not send stays `None`, never zero.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub state: String,
    pub nozzle: Option<f64>,
    pub nozzle_target: Option<f64>,
    pub bed: Option<f64>,
    pub bed_target: Option<f64>,
    pub nozzle_diameter: Option<String>,
    /// The material declared for the external spool. `None` when nothing is declared.
    pub spool_material: Option<String>,
    pub developer_mode: DeveloperMode,
}

impl Snapshot {
    /// Reads a full report. Returns `None` for a partial one.
    pub fn from_message(message: &Value) -> Option<Self> {
        let print = message.get("print")?;
        let number = |key: &str| match print.get(key)? {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.parse().ok().filter(|number: &f64| number.is_finite()),
            _ => None,
        };
        let text = |value: Option<&Value>| match value? {
            Value::String(text) if !text.is_empty() => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        };
        let snapshot = Self {
            state: text(print.get("gcode_state"))?,
            nozzle: number("nozzle_temper"),
            nozzle_target: number("nozzle_target_temper"),
            bed: number("bed_temper"),
            bed_target: number("bed_target_temper"),
            nozzle_diameter: text(print.get("nozzle_diameter")),
            spool_material: text(print.pointer("/vt_tray/tray_type")),
            developer_mode: developer_mode(print.get("fun")),
        };
        (snapshot.nozzle.is_some() && snapshot.bed.is_some()).then_some(snapshot)
    }
}

/// `fun` is a set of flags in hexadecimal. Bit 29 is said to mean "commands must be signed", which
/// developer mode turns off. To be confirmed on the printer.
pub(crate) fn developer_mode(fun: Option<&Value>) -> DeveloperMode {
    const SIGNATURE_REQUIRED: u64 = 1 << 29;
    let flags = fun
        .and_then(Value::as_str)
        .and_then(|text| u64::from_str_radix(text, 16).ok());
    match flags {
        Some(flags) if flags & SIGNATURE_REQUIRED != 0 => DeveloperMode::LooksOff,
        Some(_) => DeveloperMode::LooksOn,
        None => DeveloperMode::Unknown,
    }
}

/// The firmware version in an answer to [`ReadRequest::Version`].
pub fn firmware(message: &Value) -> Option<&str> {
    let modules = message.pointer("/info/module")?.as_array()?;
    let main = modules.iter().find(|module| module["name"] == "ota")?;
    main["sw_ver"].as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_two_harmless_requests_exist() {
        let payloads = ReadRequest::ALL.map(ReadRequest::payload);
        assert_eq!(
            payloads,
            [
                json!({ "info": { "sequence_id": "0", "command": "get_version" } }),
                json!({ "pushing": {
                    "sequence_id": "1", "command": "pushall", "version": 1, "push_target": 1
                } }),
            ]
        );
    }

    #[test]
    fn missing_values_stay_unknown() {
        let partial = json!({ "print": { "nozzle_temper": 25.0 } });
        assert_eq!(Snapshot::from_message(&partial), None);

        let full = json!({ "print": {
            "gcode_state": "IDLE", "nozzle_temper": 25.5, "bed_temper": "24", "vt_tray": { "tray_type": "" }
        } });
        let snapshot = Snapshot::from_message(&full).unwrap();
        assert_eq!(snapshot.bed, Some(24.0));
        assert_eq!(snapshot.nozzle_target, None);
        assert_eq!(snapshot.spool_material, None);
        assert_eq!(snapshot.developer_mode, DeveloperMode::Unknown);
    }

    #[test]
    fn reads_the_developer_mode_flag() {
        // Both values are quoted in the source code of ha-bambulab.
        let mode = |fun: &str| developer_mode(Some(&json!(fun)));
        assert_eq!(mode("3EC1AFFF9CFF"), DeveloperMode::LooksOff);
        assert_eq!(mode("3EC18FFF9CFF"), DeveloperMode::LooksOn);
        assert_eq!(mode("?"), DeveloperMode::Unknown);
    }
}
