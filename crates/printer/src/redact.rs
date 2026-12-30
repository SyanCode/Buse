//! Removes what identifies the user or the printer from anything written to disk.

use std::net::Ipv4Addr;

use serde_json::Value;

use crate::Target;
use crate::access_code::AccessCode;

const MASK: &str = "<masqué>";
const LONG_TEXT: usize = 64;

pub struct Redactor {
    serial: String,
    host: Ipv4Addr,
    code: AccessCode,
}

impl Redactor {
    pub fn new(target: &Target, code: &AccessCode) -> Self {
        Self {
            serial: target.serial.clone(),
            host: target.host,
            code: code.clone(),
        }
    }

    pub fn text(&self, text: &str) -> String {
        [self.code.expose(), &self.serial, &self.host.to_string()]
            .into_iter()
            .fold(text.to_owned(), |text, secret| text.replace(secret, MASK))
    }

    /// Masks private values and keeps the shape of the message.
    pub fn message(&self, value: &Value) -> Value {
        self.value("", value)
    }

    fn value(&self, key: &str, value: &Value) -> Value {
        match value {
            Value::Object(fields) => fields
                .iter()
                .map(|(key, value)| (self.text(key), self.value(key, value)))
                .collect(),
            Value::Array(items) => items.iter().map(|item| self.value(key, item)).collect(),
            Value::String(text) if text.is_empty() => value.clone(),
            Value::Bool(_) | Value::Null => value.clone(),
            _ if is_private(key) => MASK.into(),
            // Module names such as "ota" are useful; any other name may come from the user.
            Value::String(text) if key == "name" && !is_module_name(text) => MASK.into(),
            Value::String(text) if text.len() > LONG_TEXT || looks_like_address(text) => {
                MASK.into()
            }
            Value::String(text) => self.text(text).into(),
            Value::Number(number) if self.is_host(number.as_u64()) => MASK.into(),
            Value::Number(_) => value.clone(),
        }
    }

    /// Some fields hold the IP address as one number, in either byte order.
    fn is_host(&self, number: Option<u64>) -> bool {
        let octets = self.host.octets();
        number == Some(u32::from_be_bytes(octets).into())
            || number == Some(u32::from_le_bytes(octets).into())
    }
}

fn is_private(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    const EXACT: [&str; 10] = [
        "sn", "ip", "mask", "gateway", "mac", "message", "msg", "param", "user_id", "job_id",
    ];
    const PARTS: [&str; 15] = [
        "url",
        "file",
        "uuid",
        "uid",
        "serial",
        "ssid",
        "token",
        "secret",
        "passw",
        "access_code",
        "project_id",
        "profile_id",
        "task_id",
        "design_id",
        "model_id",
    ];
    EXACT.contains(&key.as_str())
        || PARTS.iter().any(|part| key.contains(part))
        || key.ends_with("_name")
}

fn is_module_name(text: &str) -> bool {
    text.len() <= 12
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"/_".contains(&byte))
}

fn looks_like_address(text: &str) -> bool {
    text.contains("://")
        || text
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .any(|part| {
                // Firmware versions such as 01.05.00.00 parse as neither, because of their zeros.
                part.parse::<Ipv4Addr>().is_ok()
            })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Ports;

    fn redactor() -> Redactor {
        let target = Target {
            host: Ipv4Addr::new(192, 168, 1, 20),
            serial: "0300TESTSERIAL1".into(),
            ports: Ports::default(),
        };
        Redactor::new(&target, &AccessCode::parse("87654321").unwrap())
    }

    #[test]
    fn masks_private_values_and_keeps_the_rest() {
        let message = json!({
            "print": {
                "gcode_file": "cadeau pour Lea.3mf",
                "subtask_name": "cadeau",
                "nozzle_temper": 25.5,
                "sn": "ABCDEF",
                "note": "device 0300TESTSERIAL1 code 87654321 at 192.168.1.20",
                "net": { "info": [{ "ip": 1, "other": 335653056_u32 }, { "other": 3232235796_u32 }] },
                "vt_tray": { "tray_type": "PETG", "tag_uid": "1234", "tray_info_idx": "GFG99" },
                "subtask_id": "9988",
                "gateway_text": "10.0.0.1",
                "sw_ver": "01.05.00.00",
                "print_type": ""
            },
            "info": { "module": [{ "name": "ota" }, { "name": "Imprimante de Syan" }] }
        });
        assert_eq!(
            redactor().message(&message),
            json!({
                "print": {
                    "gcode_file": MASK,
                    "subtask_name": MASK,
                    "nozzle_temper": 25.5,
                    "sn": MASK,
                    "note": MASK,
                    "net": { "info": [{ "ip": MASK, "other": MASK }, { "other": MASK }] },
                    "vt_tray": { "tray_type": "PETG", "tag_uid": MASK, "tray_info_idx": "GFG99" },
                    "subtask_id": MASK,
                    "gateway_text": MASK,
                    "sw_ver": "01.05.00.00",
                    "print_type": ""
                },
                "info": { "module": [{ "name": "ota" }, { "name": MASK }] }
            })
        );
    }

    #[test]
    fn masks_secrets_inside_error_texts() {
        let text = redactor().text("530 bblp 87654321 refused by 192.168.1.20 (0300TESTSERIAL1)");
        assert_eq!(text, format!("530 bblp {MASK} refused by {MASK} ({MASK})"));
    }
}
