//! The profiles built into Buse, and the settings that can be changed in them.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

type Profile = Map<String, Value>;

fn parse(text: &str) -> Profile {
    serde_json::from_str(text).expect("built-in profiles are valid")
}

static MACHINE: &str = include_str!("../profiles/machine.json");
static STANDARD: LazyLock<Profile> =
    LazyLock::new(|| parse(include_str!("../profiles/process-standard.json")));
static DRAFT: LazyLock<Profile> =
    LazyLock::new(|| parse(include_str!("../profiles/process-draft.json")));

/// The plate sold with the A1 mini, and the only one Buse prepares files for.
pub const PLATE: &str = "Textured PEI Plate";
/// Highest temperatures the A1 mini is made for, in °C.
pub const MAX_NOZZLE: u16 = 300;
pub const MAX_BED: u16 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Material {
    Pla,
    PlaMatte,
    PlaSilk,
    Petg,
    PetgHf,
    Tpu,
}

impl Material {
    pub const ALL: [Self; 6] = [
        Self::Pla,
        Self::PlaMatte,
        Self::PlaSilk,
        Self::Petg,
        Self::PetgHf,
        Self::Tpu,
    ];

    fn profile(self) -> Profile {
        parse(match self {
            Self::Pla => include_str!("../profiles/filament-pla.json"),
            Self::PlaMatte => include_str!("../profiles/filament-pla-matte.json"),
            Self::PlaSilk => include_str!("../profiles/filament-pla-silk.json"),
            Self::Petg => include_str!("../profiles/filament-petg.json"),
            Self::PetgHf => include_str!("../profiles/filament-petg-hf.json"),
            Self::Tpu => include_str!("../profiles/filament-tpu.json"),
        })
    }

    /// The family, as written in sliced files and in the printer's state.
    pub fn family(self) -> &'static str {
        match self {
            Self::Pla | Self::PlaMatte | Self::PlaSilk => "PLA",
            Self::Petg | Self::PetgHf => "PETG",
            Self::Tpu => "TPU",
        }
    }

    /// The printer's identifier for this profile, as OrcaSlicer writes it in sliced files.
    pub fn printer_profile(self) -> &'static str {
        match self {
            Self::Pla => "GFL99",
            Self::PlaMatte => "GFA01",
            Self::PlaSilk => "GFL96",
            Self::Petg => "GFG99",
            Self::PetgHf => "GFG02",
            Self::Tpu => "GFU99",
        }
    }

    pub fn heat(self) -> Heat {
        let profile = self.profile();
        let read = |key: &str| {
            let text = profile[key][0].as_str().unwrap_or_default();
            text.parse().expect("built-in temperatures are numbers")
        };
        Heat {
            nozzle: read("nozzle_temperature"),
            nozzle_min: read("nozzle_temperature_range_low"),
            nozzle_max: read("nozzle_temperature_range_high").min(MAX_NOZZLE),
            bed: read("textured_plate_temp"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heat {
    pub nozzle: u16,
    pub nozzle_min: u16,
    pub nozzle_max: u16,
    pub bed: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Quality {
    Fast,
    #[default]
    Normal,
    Strong,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::Fast, Self::Normal, Self::Strong];

    fn profile(self) -> Profile {
        match self {
            Self::Fast => DRAFT.clone(),
            Self::Normal => STANDARD.clone(),
            Self::Strong => {
                let mut profile = STANDARD.clone();
                profile.insert("wall_loops".into(), "4".into());
                profile.insert("sparse_infill_density".into(), "30%".into());
                profile
            }
        }
    }
}

/// Changed settings, by name.
pub type Overrides = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub key: &'static str,
    pub kind: Kind,
    /// Shown before the others, with a translated name.
    pub common: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Kind {
    Switch,
    Number { min: f64, max: f64 },
    Percent { max: f64 },
    Choice { values: &'static [&'static str] },
}

impl Kind {
    fn accepts(&self, value: &str) -> bool {
        let between = |text: &str, min: f64, max: f64| {
            let plain = text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.' || byte == b'-');
            plain && text.parse().is_ok_and(|n: f64| (min..=max).contains(&n))
        };
        match self {
            Self::Switch => value == "0" || value == "1",
            Self::Number { min, max } => between(value, *min, *max),
            Self::Percent { max } => value
                .strip_suffix('%')
                .is_some_and(|number| between(number, 0.0, *max)),
            Self::Choice { values } => values.contains(&value),
        }
    }
}

const PATTERNS: &[&str] = &[
    "grid",
    "gyroid",
    "cubic",
    "adaptivecubic",
    "honeycomb",
    "triangles",
    "line",
    "lightning",
];

fn common() -> Vec<(&'static str, Kind)> {
    let number = |min, max| Kind::Number { min, max };
    vec![
        ("layer_height", number(0.08, 0.28)),
        ("initial_layer_print_height", number(0.12, 0.28)),
        ("wall_loops", number(1.0, 20.0)),
        ("top_shell_layers", number(0.0, 20.0)),
        ("bottom_shell_layers", number(0.0, 20.0)),
        ("sparse_infill_density", Kind::Percent { max: 100.0 }),
        ("sparse_infill_pattern", Kind::Choice { values: PATTERNS }),
        (
            "seam_position",
            Kind::Choice {
                values: &["aligned", "nearest", "back", "random"],
            },
        ),
        ("enable_support", Kind::Switch),
        (
            "support_type",
            Kind::Choice {
                values: &["tree(auto)", "normal(auto)"],
            },
        ),
        ("support_threshold_angle", number(1.0, 89.0)),
        ("support_on_build_plate_only", Kind::Switch),
        ("support_top_z_distance", number(0.0, 1.0)),
        (
            "brim_type",
            Kind::Choice {
                values: &["auto_brim", "outer_only", "no_brim"],
            },
        ),
        ("brim_width", number(0.0, 20.0)),
        ("elefant_foot_compensation", number(0.0, 1.0)),
        ("xy_hole_compensation", number(-1.0, 1.0)),
        ("xy_contour_compensation", number(-1.0, 1.0)),
        (
            "ironing_type",
            Kind::Choice {
                values: &["no ironing", "top", "topmost", "solid"],
            },
        ),
        (
            "wall_generator",
            Kind::Choice {
                values: &["classic", "arachne"],
            },
        ),
        ("spiral_mode", Kind::Switch),
        ("outer_wall_speed", number(5.0, 500.0)),
        ("inner_wall_speed", number(5.0, 500.0)),
        ("sparse_infill_speed", number(5.0, 500.0)),
        ("initial_layer_speed", number(5.0, 150.0)),
    ]
}

/// Settings with no meaning for one external spool, or that need a check Buse does not make.
fn is_left_out(key: &str) -> bool {
    [
        "filament",
        "tower",
        "wrapping",
        "print_",
        "raft_",
        "circle_compensation",
    ]
    .iter()
    .any(|part| key.contains(part))
}

fn text(value: &Value) -> &str {
    value.as_str().or_else(|| value[0].as_str()).unwrap_or("")
}

/// Every setting that can be changed. Names, custom G-code and scripts are not among them.
pub static SETTINGS: LazyLock<Vec<Setting>> = LazyLock::new(|| {
    let mut settings: Vec<_> = common()
        .into_iter()
        .map(|(key, kind)| Setting {
            key,
            kind,
            common: true,
        })
        .collect();
    for (key, value) in STANDARD.iter() {
        if is_left_out(key) || settings.iter().any(|setting| setting.key == key) {
            continue;
        }
        let value = text(value);
        let kind = if let Some(percent) = value.strip_suffix('%') {
            if percent.parse::<f64>().is_err() {
                continue;
            }
            Kind::Percent { max: 200.0 }
        } else if let Ok(number) = value.parse::<f64>() {
            let limit = (number.abs() * 10.0).max(100.0);
            let min = if number < 0.0 { -limit } else { 0.0 };
            Kind::Number { min, max: limit }
        } else {
            continue;
        };
        settings.push(Setting {
            key: key.as_str(),
            kind,
            common: false,
        });
    }
    settings
});

pub fn accepts(key: &str, value: &str) -> bool {
    SETTINGS
        .iter()
        .find(|setting| setting.key == key)
        .is_some_and(|setting| setting.kind.accepts(value))
}

/// The value of every setting for a quality, before any change.
pub fn defaults(quality: Quality) -> Overrides {
    let profile = quality.profile();
    SETTINGS
        .iter()
        .map(|setting| {
            let value = match profile.get(setting.key) {
                Some(value) => text(value).to_owned(),
                // OrcaSlicer's own default, absent from the profiles.
                None if setting.key == "brim_type" => "auto_brim".to_owned(),
                None => String::new(),
            };
            (setting.key.to_owned(), value)
        })
        .collect()
}

pub(crate) struct Files {
    pub machine: &'static str,
    pub process: String,
    pub filament: String,
}

pub(crate) fn files(
    quality: Quality,
    material: Material,
    nozzle: Option<u16>,
    overrides: &Overrides,
) -> Result<Files, String> {
    let mut process = quality.profile();
    for (key, value) in overrides {
        if !accepts(key, value) {
            return Err(key.clone());
        }
        let value = Value::from(value.as_str());
        let value = match process.get(key) {
            Some(Value::Array(_)) => Value::Array(vec![value]),
            _ => value,
        };
        process.insert(key.clone(), value);
    }
    let mut filament = material.profile();
    if let Some(nozzle) = nozzle {
        let heat = material.heat();
        if !(heat.nozzle_min..=heat.nozzle_max).contains(&nozzle) {
            return Err("nozzle_temperature".into());
        }
        for key in ["nozzle_temperature", "nozzle_temperature_initial_layer"] {
            filament.insert(key.into(), vec![nozzle.to_string()].into());
        }
    }
    Ok(Files {
        machine: MACHINE,
        process: Value::Object(process).to_string(),
        filament: Value::Object(filament).to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_stays_within_the_machine() {
        for material in Material::ALL {
            let heat = material.heat();
            assert!(heat.nozzle_min <= heat.nozzle && heat.nozzle <= heat.nozzle_max);
            assert!(heat.nozzle_max <= MAX_NOZZLE && heat.bed <= MAX_BED);
            assert_eq!(material.profile()["filament_type"][0], material.family());
        }
    }

    #[test]
    fn defaults_are_accepted_by_their_own_limits() {
        for quality in Quality::ALL {
            for (key, value) in defaults(quality) {
                assert!(accepts(&key, &value), "{key} = {value:?}");
            }
        }
    }

    #[test]
    fn code_and_unknown_settings_are_refused() {
        for key in [
            "post_process",
            "machine_start_gcode",
            "layer_change_gcode",
            "name",
        ] {
            assert!(!accepts(key, "1"), "{key}");
        }
        assert!(!accepts("layer_height", "0.5"));
        assert!(!accepts("layer_height", "NaN"));
        assert!(!accepts("wall_loops", "2\nM104 S300"));
    }

    #[test]
    fn a_temperature_outside_the_material_is_refused() {
        let none = Overrides::new();
        assert!(files(Quality::Normal, Material::Pla, Some(255), &none).is_err());
        let files = files(Quality::Normal, Material::Petg, Some(240), &none).unwrap();
        assert!(files.filament.contains(r#""nozzle_temperature":["240"]"#));
    }

    #[test]
    fn strong_changes_only_what_is_announced() {
        let (normal, strong) = (defaults(Quality::Normal), defaults(Quality::Strong));
        let changed: Vec<_> = strong
            .iter()
            .filter(|(key, value)| normal[*key] != **value)
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        assert_eq!(changed, ["sparse_infill_density=30%", "wall_loops=4"]);
    }
}
