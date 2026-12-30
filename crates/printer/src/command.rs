//! Every command Buse can send to a printer. There is no way to send raw G-code or a temperature.

use serde::Serialize;
use serde_json::{Value, json};

use crate::state::error_code;

/// The slot number of the external spool.
const EXTERNAL_SPOOL: u16 = 254;
/// The unit number that goes with it. Read in the source of Bambu Studio, not confirmed on an
/// A1 mini.
const EXTERNAL_UNIT: u16 = 255;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Pause,
    Resume,
    Stop,
    Light(bool),
    /// Tells the printer which filament is mounted. Nothing moves or heats.
    DeclareSpool {
        material: String,
        /// `RRGGBB`
        color: String,
        profile: String,
        nozzle_min: u16,
        nozzle_max: u16,
    },
    /// Starts a sliced file that is already at the root of the storage.
    Start {
        file: String,
        title: String,
    },
}

impl Command {
    fn section(&self) -> &'static str {
        match self {
            Self::Light(_) => "system",
            _ => "print",
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Stop => "stop",
            Self::Light(_) => "ledctrl",
            Self::DeclareSpool { .. } => "ams_filament_setting",
            Self::Start { .. } => "project_file",
        }
    }

    pub(crate) fn payload(&self, sequence: &str) -> Value {
        let mut body = match self {
            Self::Pause | Self::Resume | Self::Stop => json!({ "param": "" }),
            Self::Light(on) => json!({
                "led_node": "chamber_light", "led_mode": if *on { "on" } else { "off" },
                "led_on_time": 500, "led_off_time": 500, "loop_times": 0, "interval_time": 0
            }),
            Self::DeclareSpool {
                material,
                color,
                profile,
                nozzle_min,
                nozzle_max,
            } => json!({
                "ams_id": EXTERNAL_UNIT, "tray_id": EXTERNAL_SPOOL, "tray_info_idx": profile,
                "tray_color": format!("{color}FF"), "tray_type": material,
                "nozzle_temp_min": nozzle_min, "nozzle_temp_max": nozzle_max
            }),
            Self::Start { file, title } => json!({
                "param": "Metadata/plate_1.gcode",
                "project_id": "0", "profile_id": "0", "task_id": "0", "subtask_id": "0",
                "subtask_name": title, "file": file, "url": format!("file:///sdcard/{file}"),
                "md5": "", "timelapse": false, "bed_type": "auto", "bed_levelling": true,
                "flow_cali": true, "vibration_cali": true, "layer_inspect": false,
                "use_ams": false, "ams_mapping": [EXTERNAL_SPOOL]
            }),
        };
        body["command"] = self.name().into();
        body["sequence_id"] = sequence.into();
        json!({ self.section(): body })
    }

    /// Reads the printer's answer to this command, if `message` is one.
    pub(crate) fn answer(&self, sequence: &str, message: &Value) -> Option<Outcome> {
        let answer = message.get(self.section())?;
        if answer["command"] != self.name() || answer["sequence_id"] != sequence {
            return None;
        }
        if let Some(code) = answer["err_code"].as_u64().filter(|code| *code != 0) {
            let code = u32::try_from(code).ok().map(error_code);
            return Some(Outcome::Refused { code });
        }
        // The printer can echo a command before it decides. Only a clear result counts.
        match answer["result"].as_str()?.to_ascii_lowercase().as_str() {
            "success" | "ok" => Some(Outcome::Accepted),
            _ => Some(Outcome::Refused { code: None }),
        }
    }
}

/// What is known after a command was sent. A command is never sent twice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Outcome {
    Accepted,
    Refused {
        code: Option<String>,
    },
    /// It left, but no answer came back: it may or may not have been carried out.
    Unconfirmed,
    /// It never left.
    NotConnected,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_print_starts_from_the_external_spool() {
        let command = Command::Start {
            file: "buse-1.gcode.3mf".into(),
            title: "Crochet".into(),
        };
        let print = &command.payload("7")["print"];
        assert_eq!(print["command"], "project_file");
        assert_eq!(print["sequence_id"], "7");
        assert_eq!(print["url"], "file:///sdcard/buse-1.gcode.3mf");
        assert_eq!(print["use_ams"], false);
        assert_eq!(print["ams_mapping"], json!([254]));
        assert_eq!(print["bed_levelling"], true);
    }

    #[test]
    fn only_a_clear_answer_counts() {
        let read = |answer: Value| Command::Pause.answer("7", &json!({ "print": answer }));
        let base = |extra: Value| {
            let mut answer = json!({ "command": "pause", "sequence_id": "7" });
            answer
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            answer
        };
        assert_eq!(read(base(json!({}))), None);
        assert_eq!(
            read(base(json!({ "result": "SUCCESS" }))),
            Some(Outcome::Accepted)
        );
        assert_eq!(
            read(base(json!({ "result": "success", "err_code": 84033543 }))),
            Some(Outcome::Refused {
                code: Some("0502-4007".into())
            })
        );
        assert_eq!(
            read(base(json!({ "result": "fail" }))),
            Some(Outcome::Refused { code: None })
        );
        assert_eq!(
            read(json!({ "command": "pause", "sequence_id": "8", "result": "success" })),
            None
        );
    }
}
