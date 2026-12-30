use std::collections::HashMap;
use std::io::{Cursor, Read as _};

use serde_json::{Value, json};

const ROOM: f64 = 24.0;
/// Ticks spent on the calibration that follows heating.
const PREPARATION: u32 = 6;
const TICKS_PER_LAYER: u32 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spool {
    pub material: String,
    /// `RRGGBBAA`
    pub color: String,
}

#[derive(Clone, Debug)]
struct Job {
    title: String,
    layers: u32,
    nozzle: f64,
    bed: f64,
    /// How long the real print would take.
    minutes: u32,
}

/// The state of the fake machine.
#[derive(Debug)]
pub struct Machine {
    pub spool: Option<Spool>,
    pub nozzle_diameter: String,
    pub files: HashMap<String, Vec<u8>>,
    /// Whether developer mode shows as on in the reports.
    pub developer_mode: bool,
    state: &'static str,
    job: Option<Job>,
    layer: u32,
    ticks: u32,
    nozzle: f64,
    bed: f64,
    light: bool,
    error: u32,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            spool: Some(Spool {
                material: "PETG".into(),
                color: "F26B1DFF".into(),
            }),
            nozzle_diameter: "0.4".into(),
            files: HashMap::new(),
            developer_mode: true,
            state: "IDLE",
            job: None,
            layer: 0,
            ticks: 0,
            nozzle: ROOM,
            bed: ROOM,
            light: true,
            error: 0,
        }
    }
}

impl Machine {
    pub fn state(&self) -> &'static str {
        self.state
    }

    pub fn layer(&self) -> u32 {
        self.layer
    }

    /// Between 0 and 1.
    pub(crate) fn progress(&self) -> f32 {
        let layers = self.job.as_ref().map_or(0, |job| job.layers);
        if layers == 0 {
            0.0
        } else {
            self.layer as f32 / layers as f32
        }
    }

    pub(crate) fn color(&self) -> [u8; 3] {
        let color = self.spool.as_ref().map_or("999999", |spool| &spool.color);
        let part = |at: usize| {
            let digits = color.get(at..at + 2).unwrap_or("99");
            u8::from_str_radix(digits, 16).unwrap_or(0x99)
        };
        [part(0), part(2), part(4)]
    }

    /// Makes the running print fail.
    pub(crate) fn fail(&mut self, error: u32) {
        self.state = "FAILED";
        self.error = error;
    }

    fn targets(&self) -> (f64, f64) {
        match (&self.job, self.state) {
            (Some(job), "PREPARE" | "RUNNING" | "PAUSE") => (job.nozzle, job.bed),
            _ => (0.0, 0.0),
        }
    }

    pub(crate) fn tick(&mut self) {
        let (nozzle, bed) = self.targets();
        self.nozzle += (nozzle.max(ROOM) - self.nozzle) * 0.35;
        self.bed += (bed.max(ROOM) - self.bed) * 0.35;
        let Some(job) = &self.job else { return };
        match self.state {
            "PREPARE" if (job.nozzle - self.nozzle).abs() < 2.0 => {
                self.ticks += 1;
                if self.ticks > PREPARATION {
                    self.state = "RUNNING";
                    self.ticks = 0;
                    self.layer = 1;
                }
            }
            "RUNNING" => {
                self.ticks += 1;
                if self.ticks >= TICKS_PER_LAYER {
                    self.ticks = 0;
                    if self.layer >= job.layers {
                        self.state = "FINISH";
                    } else {
                        self.layer += 1;
                    }
                }
            }
            _ => {}
        }
    }

    /// Everything a full report holds.
    pub(crate) fn report(&self) -> Value {
        let (nozzle_target, bed_target) = self.targets();
        let layers = self.job.as_ref().map_or(0, |job| job.layers);
        let spool = match &self.spool {
            Some(spool) => {
                json!({ "id": "254", "tray_type": spool.material, "tray_color": spool.color })
            }
            None => json!({ "id": "254", "tray_type": "", "tray_color": "00000000" }),
        };
        let round = |value: f64| (value * 10.0).round() / 10.0;
        json!({
            "gcode_state": self.state,
            "nozzle_temper": round(self.nozzle), "nozzle_target_temper": nozzle_target,
            "bed_temper": round(self.bed), "bed_target_temper": bed_target,
            "nozzle_diameter": self.nozzle_diameter,
            "layer_num": self.layer, "total_layer_num": layers,
            "mc_percent": (self.progress() * 100.0) as u32,
            "mc_remaining_time": self.job.as_ref().map_or(0, |job| {
                (f64::from(job.minutes) * f64::from(1.0 - self.progress())) as u32
            }),
            "subtask_name": self.job.as_ref().map_or("", |job| &job.title),
            "vt_tray": spool,
            "lights_report": [{ "node": "chamber_light", "mode": if self.light { "on" } else { "off" } }],
            "print_error": self.error,
            // Both values are quoted in the source code of ha-bambulab.
            "fun": if self.developer_mode { "3EC18FFF9CFF" } else { "3EC1AFFF9CFF" }
        })
    }

    /// Carries out a command and says whether it made sense.
    pub(crate) fn obey(&mut self, body: &Value) -> bool {
        let command = body["command"].as_str().unwrap_or_default();
        match (command, self.state) {
            ("pause", "RUNNING" | "PREPARE") => self.state = "PAUSE",
            ("resume", "PAUSE") => self.state = "RUNNING",
            ("stop", "RUNNING" | "PREPARE" | "PAUSE") => {
                self.state = "FAILED";
                self.error = 0;
            }
            ("ledctrl", _) => self.light = body["led_mode"] == "on",
            ("ams_filament_setting", _) if body["tray_id"] == 254 => {
                let text = |key: &str| body[key].as_str().unwrap_or_default().to_owned();
                self.spool = Some(Spool {
                    material: text("tray_type"),
                    color: text("tray_color"),
                });
            }
            ("project_file", "IDLE" | "FINISH" | "FAILED") => {
                let url = body["url"].as_str().unwrap_or_default();
                let name = url.strip_prefix("file:///sdcard/").unwrap_or_default();
                let title = body["subtask_name"].as_str().unwrap_or_default();
                let Some(job) = self.files.get(name).and_then(|file| read_job(file, title)) else {
                    return false;
                };
                self.job = Some(job);
                self.state = "PREPARE";
                self.layer = 0;
                self.ticks = 0;
                self.error = 0;
            }
            _ => return false,
        }
        true
    }
}

/// Reads what the machine needs in a sliced file.
fn read_job(file: &[u8], title: &str) -> Option<Job> {
    let mut archive = zip::ZipArchive::new(Cursor::new(file)).ok()?;
    let mut gcode = String::new();
    let mut entry = archive.by_name("Metadata/plate_1.gcode").ok()?;
    entry.read_to_string(&mut gcode).ok()?;
    let setting = |name: &str| {
        gcode.lines().find_map(|line| {
            let line = line.strip_prefix("; ")?.strip_prefix(name)?;
            line.trim_start_matches([' ', '=', ':']).parse::<f64>().ok()
        })
    };
    let time = gcode
        .split("total estimated time: ")
        .nth(1)?
        .lines()
        .next()?;
    let minutes = time.split(' ').filter_map(|part| {
        let (amount, unit) = part.split_at_checked(part.len().checked_sub(1)?)?;
        let amount: u32 = amount.parse().ok()?;
        Some(match unit {
            "d" => amount * 24 * 60,
            "h" => amount * 60,
            "m" => amount,
            _ => 0,
        })
    });
    Some(Job {
        title: title.to_owned(),
        minutes: minutes.sum(),
        layers: setting("total layer number")? as u32,
        nozzle: setting("nozzle_temperature")?,
        bed: setting("textured_plate_temp")?,
    })
}
