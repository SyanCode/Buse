use buse_slicer::Material;
use buse_slicer::settings::Heat;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spool {
    /// Zero until it is saved.
    #[serde(default)]
    pub id: i64,
    pub material: Material,
    pub brand: String,
    pub color_name: String,
    /// `RRGGBB`, in capitals.
    pub color: String,
    pub transparent: bool,
    /// In grams.
    pub remaining: f64,
    /// Replaces the temperature of the profile, within the limits of the material.
    pub nozzle: Option<u16>,
}

impl Spool {
    /// Trims texts and refuses values that make no sense.
    pub fn checked(mut self) -> Option<Self> {
        let clean = |text: &str| -> String {
            let text = text.chars().filter(|c| !c.is_control()).take(40);
            text.collect::<String>().trim().to_owned()
        };
        self.brand = clean(&self.brand);
        self.color_name = clean(&self.color_name);
        self.color.make_ascii_uppercase();
        let heat = self.heat();
        let valid = self.color.len() == 6
            && self.color.bytes().all(|byte| byte.is_ascii_hexdigit())
            && (0.0..=10_000.0).contains(&self.remaining)
            && (heat.nozzle_min..=heat.nozzle_max).contains(&heat.nozzle);
        valid.then_some(self)
    }

    pub fn heat(&self) -> Heat {
        let heat = self.material.heat();
        Heat {
            nozzle: self.nozzle.unwrap_or(heat.nozzle),
            ..heat
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn orange_petg() -> Spool {
        Spool {
            id: 1,
            material: Material::Petg,
            brand: "Sunlu".into(),
            color_name: "Orange".into(),
            color: "F26B1D".into(),
            transparent: false,
            remaining: 800.0,
            nozzle: None,
        }
    }

    #[test]
    fn temperatures_outside_the_material_are_refused() {
        let with = |nozzle| Spool {
            nozzle: Some(nozzle),
            ..orange_petg()
        };
        assert!(with(240).checked().is_some());
        assert!(with(200).checked().is_none());
        assert!(with(300).checked().is_none());
    }

    #[test]
    fn colors_are_checked() {
        let with = |color: &str| Spool {
            color: color.into(),
            ..orange_petg()
        };
        assert_eq!(with("ff00aa").checked().unwrap().color, "FF00AA");
        assert!(with("red").checked().is_none());
    }
}
