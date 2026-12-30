//! Reads back what OrcaSlicer produced. The file is the truth, not the settings that were asked.

use std::fs;
use std::io::{Cursor, Read as _};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

const MAX_GCODE: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sliced {
    /// SHA-256 of the file to print.
    pub hash: String,
    pub seconds: u32,
    pub grams: f64,
    /// The family written in the file: PLA, PETG, TPU…
    pub material: String,
    pub printer: String,
    pub nozzle_diameter: String,
    pub plate: String,
    /// Temperatures the file asks for while it prints, in °C.
    pub nozzle: u16,
    pub bed: u16,
    /// Hottest the nozzle gets at any time, purge included.
    pub highest_nozzle: u16,
    /// Height of the top of each layer, in mm.
    pub layers: Vec<f64>,
    /// Some of the part hangs over nothing, and supports are off.
    pub overhangs: bool,
    pub supports: bool,
}

/// The fingerprint of a file.
pub fn hash(content: &[u8]) -> String {
    let digest = Sha256::digest(content);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn read(folder: &Path, file: &Path, overhangs: bool) -> Option<Sliced> {
    let content = fs::read(file).ok()?;
    let gcode = gcode(&content)?;
    let statistics = fs::read(folder.join("plate_1.statistics.json")).ok()?;
    let statistics: Value = serde_json::from_slice(&statistics).ok()?;
    let layers: Vec<f64> = statistics["layers"]
        .as_array()?
        .iter()
        .filter_map(|layer| layer["z"].as_f64())
        .collect();
    let config = Config::read(&gcode);
    let heating = heating(&gcode);
    if layers.is_empty() {
        return None;
    }
    Some(Sliced {
        hash: hash(&content),
        seconds: statistics["summary"]["time"].as_f64()?.round() as u32,
        grams: statistics["summary"]["weight"].as_f64()?,
        material: config.filament_type?,
        printer: config.printer_model?,
        nozzle_diameter: config.nozzle_diameter?,
        plate: config.curr_bed_type?,
        nozzle: heating.nozzle?,
        highest_nozzle: heating.highest,
        bed: heating.bed?,
        layers,
        overhangs,
        supports: config.enable_support.as_deref() == Some("1"),
    })
}

fn gcode(file: &[u8]) -> Option<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(file)).ok()?;
    let entry = archive.by_name("Metadata/plate_1.gcode").ok()?;
    let mut gcode = String::new();
    entry.take(MAX_GCODE).read_to_string(&mut gcode).ok()?;
    Some(gcode)
}

#[derive(Default)]
struct Config {
    filament_type: Option<String>,
    printer_model: Option<String>,
    nozzle_diameter: Option<String>,
    curr_bed_type: Option<String>,
    enable_support: Option<String>,
}

impl Config {
    fn read(gcode: &str) -> Self {
        let mut config = Self::default();
        for line in gcode.lines() {
            let Some((key, value)) = line
                .strip_prefix("; ")
                .and_then(|line| line.split_once(" = "))
            else {
                continue;
            };
            let slot = match key {
                "filament_type" => &mut config.filament_type,
                "printer_model" => &mut config.printer_model,
                "nozzle_diameter" => &mut config.nozzle_diameter,
                "curr_bed_type" => &mut config.curr_bed_type,
                "enable_support" => &mut config.enable_support,
                _ => continue,
            };
            *slot = Some(value.trim().trim_matches('"').to_owned());
        }
        config
    }
}

#[derive(Debug, Default, PartialEq)]
struct Heating {
    /// While the part is printed.
    nozzle: Option<u16>,
    bed: Option<u16>,
    /// At any time. The A1 mini's start sequence purges hotter than it prints.
    highest: u16,
}

/// Reads the heating commands that will run, ignoring what is only a comment.
fn heating(gcode: &str) -> Heating {
    let mut heating = Heating::default();
    let mut printing = false;
    for line in gcode.lines() {
        if line.starts_with("; CHANGE_LAYER") {
            printing = true;
            continue;
        }
        let command = line.split(';').next().unwrap_or_default();
        let mut words = command.split_ascii_whitespace();
        let (is_nozzle, slot) = match words.next() {
            Some("M104" | "M109") => (true, &mut heating.nozzle),
            Some("M140" | "M190") => (false, &mut heating.bed),
            _ => continue,
        };
        let Some(value) = words.find_map(|word| word.strip_prefix('S')?.parse::<f64>().ok()) else {
            continue;
        };
        let value = value.ceil() as u16;
        // Before the first layer the last order wins. After it, the hottest does.
        *slot = Some(if printing {
            slot.unwrap_or(0).max(value)
        } else {
            value
        });
        if is_nozzle {
            heating.highest = heating.highest.max(value);
        }
    }
    heating
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_purge_is_told_apart_from_the_print() {
        let gcode = "; M104 S400\nM104 S270 ; purge\nM109 S250 ; heat\nM190 S65.5\n\
            ; CHANGE_LAYER\nM104 S255\nG1 S999\n; CHANGE_LAYER\nM140 S0\nM104 S0\n";
        let expected = Heating {
            nozzle: Some(255),
            bed: Some(66),
            highest: 270,
        };
        assert_eq!(heating(gcode), expected);
        assert_eq!(heating("G28\n"), Heating::default());
    }
}
