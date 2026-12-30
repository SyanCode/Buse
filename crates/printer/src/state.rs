//! The printer's state, rebuilt from one full report and the partial ones that follow.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::status::{DeveloperMode, developer_mode};

/// What the printer is doing. An unexpected word is kept as is, never guessed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "raw")]
pub enum Phase {
    Idle,
    Preparing,
    Printing,
    Paused,
    Finished,
    Failed,
    Other(String),
}

impl Phase {
    fn parse(text: &str) -> Self {
        match text {
            "IDLE" => Self::Idle,
            "PREPARE" | "SLICING" => Self::Preparing,
            "RUNNING" => Self::Printing,
            "PAUSE" => Self::Paused,
            "FINISH" => Self::Finished,
            "FAILED" => Self::Failed,
            other => Self::Other(other.chars().take(40).collect()),
        }
    }

    /// Whether a new print may be sent. Anything unknown counts as busy.
    pub fn is_free(&self) -> bool {
        matches!(self, Self::Idle | Self::Finished | Self::Failed)
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Self::Preparing | Self::Printing | Self::Paused)
    }
}

/// The filament the printer was told is on the external spool holder. It cannot see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredSpool {
    pub material: String,
    /// `RRGGBB`
    pub color: Option<String>,
}

/// Every value the printer did not send is `None`, never zero.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterState {
    pub phase: Phase,
    pub nozzle: Option<f64>,
    pub nozzle_target: Option<f64>,
    pub bed: Option<f64>,
    pub bed_target: Option<f64>,
    pub nozzle_diameter: Option<f64>,
    pub layer: Option<u32>,
    pub total_layers: Option<u32>,
    pub percent: Option<u32>,
    pub remaining_minutes: Option<u32>,
    pub job: Option<String>,
    pub spool: Option<DeclaredSpool>,
    pub light: Option<bool>,
    /// `0502-4007`
    pub error: Option<String>,
    pub developer_mode: DeveloperMode,
}

/// Merges reports. Objects are merged at every depth; lists and plain values are replaced.
#[derive(Debug, Default)]
pub struct Reports {
    merged: Map<String, Value>,
}

impl Reports {
    /// Returns the state once a full report has been seen, and `None` before that.
    pub fn apply(&mut self, message: &Value) -> Option<PrinterState> {
        if let Some(print) = message.get("print").and_then(Value::as_object) {
            merge(&mut self.merged, print);
        }
        read(&self.merged)
    }
}

fn merge(target: &mut Map<String, Value>, update: &Map<String, Value>) {
    for (key, value) in update {
        match (target.get_mut(key), value) {
            (Some(Value::Object(old)), Value::Object(new)) => merge(old, new),
            _ => {
                target.insert(key.clone(), value.clone());
            }
        }
    }
}

fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
    .filter(|number: &f64| number.is_finite())
}

fn count(value: Option<&Value>) -> Option<u32> {
    let number = number(value)?;
    (0.0..=10_000_000.0)
        .contains(&number)
        .then_some(number as u32)
}

fn text(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.trim();
    (!text.is_empty()).then(|| text.chars().filter(|c| !c.is_control()).take(200).collect())
}

fn read(print: &Map<String, Value>) -> Option<PrinterState> {
    let phase = Phase::parse(print.get("gcode_state")?.as_str()?);
    let nozzle = number(print.get("nozzle_temper"));
    let bed = number(print.get("bed_temper"));
    if nozzle.is_none() && bed.is_none() {
        return None;
    }
    let spool = print.get("vt_tray").and_then(|tray| {
        Some(DeclaredSpool {
            material: text(tray.get("tray_type"))?,
            color: text(tray.get("tray_color")).and_then(|color| rgb(&color)),
        })
    });
    let light = print
        .get("lights_report")
        .and_then(Value::as_array)
        .and_then(|lights| {
            let light = lights
                .iter()
                .find(|light| light["node"] == "chamber_light")?;
            Some(light["mode"] == "on")
        });
    let error = count_error(print.get("print_error")).map(error_code);
    Some(PrinterState {
        phase,
        nozzle,
        nozzle_target: number(print.get("nozzle_target_temper")),
        bed,
        bed_target: number(print.get("bed_target_temper")),
        nozzle_diameter: number(print.get("nozzle_diameter")),
        layer: count(print.get("layer_num")),
        total_layers: count(print.get("total_layer_num")),
        percent: count(print.get("mc_percent")).filter(|percent| *percent <= 100),
        remaining_minutes: count(print.get("mc_remaining_time")),
        job: text(print.get("subtask_name")),
        spool,
        light,
        error,
        developer_mode: developer_mode(print.get("fun")),
    })
}

fn count_error(value: Option<&Value>) -> Option<u32> {
    let code = u32::try_from(value?.as_u64()?).ok()?;
    (code != 0).then_some(code)
}

/// Writes a code the way the printer and its documentation do.
pub fn error_code(code: u32) -> String {
    format!("{:04X}-{:04X}", code >> 16, code & 0xffff)
}

fn rgb(color: &str) -> Option<String> {
    let rgb = color.get(..6)?;
    rgb.bytes()
        .all(|byte| byte.is_ascii_hexdigit())
        .then(|| rgb.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn full() -> Value {
        json!({ "print": {
            "gcode_state": "RUNNING", "nozzle_temper": 254.8, "nozzle_target_temper": 255,
            "bed_temper": 70, "layer_num": 3, "total_layer_num": 50, "nozzle_diameter": "0.4",
            "vt_tray": { "tray_type": "PETG", "tray_color": "ff7a1aFF", "id": "254" },
            "lights_report": [{ "node": "chamber_light", "mode": "on" }], "print_error": 0
        } })
    }

    #[test]
    fn a_partial_report_alone_is_not_a_state() {
        let mut reports = Reports::default();
        let partial = json!({ "print": { "nozzle_temper": 25.0 } });
        assert_eq!(reports.apply(&partial), None);
        assert_eq!(reports.apply(&json!({ "info": {} })), None);
    }

    #[test]
    fn nested_values_survive_a_partial_report() {
        let mut reports = Reports::default();
        reports.apply(&full()).unwrap();
        let state = reports
            .apply(&json!({ "print": { "layer_num": 4, "vt_tray": { "tray_color": "0000FFFF" } } }))
            .unwrap();
        assert_eq!(state.layer, Some(4));
        assert_eq!(state.nozzle, Some(254.8));
        let spool = state.spool.unwrap();
        assert_eq!(spool.material, "PETG");
        assert_eq!(spool.color.as_deref(), Some("0000FF"));
    }

    #[test]
    fn what_is_not_known_is_not_invented() {
        let mut reports = Reports::default();
        let state = reports
            .apply(
                &json!({ "print": { "gcode_state": "DANCING", "bed_temper": "24",
                "vt_tray": { "tray_type": "" }, "mc_percent": 101 } }),
            )
            .unwrap();
        assert_eq!(state.phase, Phase::Other("DANCING".into()));
        assert!(!state.phase.is_free());
        assert_eq!(state.nozzle, None);
        assert_eq!(state.spool, None);
        assert_eq!(state.percent, None);
        assert_eq!(state.light, None);
    }

    #[test]
    fn errors_are_written_like_the_printer_does() {
        let mut reports = Reports::default();
        let mut message = full();
        message["print"]["print_error"] = json!(0x0502_4007);
        let state = reports.apply(&message).unwrap();
        assert_eq!(state.error.as_deref(), Some("0502-4007"));
    }
}
