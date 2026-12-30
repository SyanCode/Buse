//! The list shown before every print. Each line is decided here, and nowhere else.

use buse_printer::state::PrinterState;
use buse_printer::status::DeveloperMode;
use buse_slicer::Sliced;
use buse_slicer::settings::MAX_BED;
use serde::Serialize;

use crate::spool::Spool;

const PRINTER: &str = "Bambu Lab A1 mini";
const NOZZLE: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Ok,
    /// Worth knowing. Does not stop anything.
    Warn,
    /// The person in front of the printer must answer.
    Ask,
    Block,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    #[serde(flatten)]
    pub subject: Subject,
    pub level: Level,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "id")]
pub enum Subject {
    /// The printer answers and is not busy.
    Printer {
        online: bool,
        free: bool,
    },
    /// Developer mode: without it, the printer refuses to start.
    Access {
        known: bool,
    },
    /// The file was sliced for the mounted spool.
    Filament {
        file: String,
        spool: Option<String>,
        nozzle: u16,
        nozzle_min: u16,
        nozzle_max: u16,
    },
    /// The printer was told about the same spool.
    Declared {
        material: Option<String>,
        color: Option<String>,
    },
    /// Printer model, nozzle and plate written in the file.
    Machine {
        nozzle: Option<f64>,
        plate: String,
    },
    Volume,
    Quantity {
        needed: f64,
        left: f64,
    },
    /// Overhangs without supports.
    Overhangs,
    /// The printer cannot see which filament is really there.
    RightSpool,
    /// Filament came out of the nozzle after this spool was loaded.
    Flowing,
    EmptyPlate,
}

pub struct Facts<'a> {
    pub online: bool,
    pub state: Option<&'a PrinterState>,
    pub sliced: &'a Sliced,
    pub spool: Option<&'a Spool>,
    pub fits: bool,
    /// Already answered since the spool was mounted.
    pub right_spool: bool,
    pub flowing: bool,
}

pub fn list(facts: &Facts) -> Vec<Check> {
    let Facts {
        online,
        state,
        sliced,
        spool,
        ..
    } = *facts;
    let block_unless = |good: bool| if good { Level::Ok } else { Level::Block };
    let mut checks = Vec::new();
    let mut add = |subject, level| checks.push(Check { subject, level });

    let free = state.is_some_and(|state| state.phase.is_free());
    add(
        Subject::Printer { online, free },
        block_unless(online && free),
    );
    match state.map_or(DeveloperMode::Unknown, |state| state.developer_mode) {
        DeveloperMode::LooksOn => {}
        // How this is read is not confirmed on an A1 mini, and the printer refuses by itself.
        DeveloperMode::LooksOff => add(Subject::Access { known: true }, Level::Warn),
        DeveloperMode::Unknown => add(Subject::Access { known: false }, Level::Warn),
    }

    let heat = spool.map(Spool::heat);
    let same_filament = spool.zip(heat).is_some_and(|(spool, heat)| {
        sliced.material == spool.material.family()
            && sliced.nozzle == heat.nozzle
            && (heat.nozzle_min..=heat.nozzle_max).contains(&sliced.nozzle)
            && sliced.highest_nozzle <= heat.nozzle_max
            && sliced.bed <= heat.bed.min(MAX_BED)
    });
    add(
        Subject::Filament {
            file: sliced.material.clone(),
            spool: spool.map(|spool| spool.material.family().to_owned()),
            nozzle: sliced.nozzle,
            nozzle_min: heat.map_or(0, |heat| heat.nozzle_min),
            nozzle_max: heat.map_or(0, |heat| heat.nozzle_max),
        },
        block_unless(same_filament),
    );

    let declared = state.and_then(|state| state.spool.as_ref());
    let same_declared = declared.zip(spool).is_some_and(|(declared, spool)| {
        declared.material == spool.material.family()
            && declared.color.as_ref() == Some(&spool.color)
    });
    add(
        Subject::Declared {
            material: declared.map(|declared| declared.material.clone()),
            color: declared.and_then(|declared| declared.color.clone()),
        },
        block_unless(same_declared),
    );

    let nozzle = state.and_then(|state| state.nozzle_diameter);
    let same_machine = sliced.printer == PRINTER
        && sliced.nozzle_diameter == "0.4"
        && sliced.plate == buse_slicer::settings::PLATE
        && nozzle.is_some_and(|nozzle| (nozzle - NOZZLE).abs() < 0.01);
    add(
        Subject::Machine {
            nozzle,
            plate: sliced.plate.clone(),
        },
        block_unless(same_machine),
    );
    add(Subject::Volume, block_unless(facts.fits));

    let left = spool.map_or(0.0, |spool| spool.remaining);
    let needed = sliced.grams;
    let level = if left >= needed {
        Level::Ok
    } else {
        Level::Warn
    };
    add(Subject::Quantity { needed, left }, level);
    if sliced.overhangs {
        add(Subject::Overhangs, Level::Warn);
    }
    if !facts.right_spool {
        add(Subject::RightSpool, Level::Ask);
    }
    if !facts.flowing {
        add(Subject::Flowing, Level::Ask);
    }
    // Asked every time. There is deliberately no way to skip it.
    add(Subject::EmptyPlate, Level::Ask);
    checks
}

pub fn blocked(checks: &[Check]) -> bool {
    checks.iter().any(|check| check.level == Level::Block)
}

#[cfg(test)]
pub(crate) mod tests {
    use buse_printer::state::{DeclaredSpool, Phase};
    use buse_slicer::Material;

    use super::*;
    use crate::spool::tests::orange_petg;

    pub fn sliced() -> Sliced {
        Sliced {
            hash: "abc".into(),
            seconds: 600,
            grams: 12.0,
            material: "PETG".into(),
            printer: PRINTER.into(),
            nozzle_diameter: "0.4".into(),
            plate: "Textured PEI Plate".into(),
            nozzle: 255,
            bed: 70,
            highest_nozzle: 270,
            layers: vec![0.2, 0.4],
            overhangs: false,
            supports: false,
        }
    }

    fn state() -> PrinterState {
        PrinterState {
            phase: Phase::Idle,
            nozzle: Some(24.0),
            nozzle_target: Some(0.0),
            bed: Some(24.0),
            bed_target: Some(0.0),
            nozzle_diameter: Some(0.4),
            layer: None,
            total_layers: None,
            percent: None,
            remaining_minutes: None,
            job: None,
            spool: Some(DeclaredSpool {
                material: "PETG".into(),
                color: Some("F26B1D".into()),
            }),
            light: None,
            error: None,
            developer_mode: DeveloperMode::LooksOn,
        }
    }

    struct Case {
        online: bool,
        state: Option<PrinterState>,
        sliced: Sliced,
        spool: Option<Spool>,
        fits: bool,
        right_spool: bool,
        flowing: bool,
    }

    /// Everything is fine, then `change` breaks one thing. Returns the lines that are not OK.
    fn after(change: impl FnOnce(&mut Case)) -> Vec<(String, Level)> {
        let mut case = Case {
            online: true,
            state: Some(state()),
            sliced: sliced(),
            spool: Some(orange_petg()),
            fits: true,
            right_spool: true,
            flowing: true,
        };
        change(&mut case);
        let checks = list(&Facts {
            online: case.online,
            state: case.state.as_ref(),
            sliced: &case.sliced,
            spool: case.spool.as_ref(),
            fits: case.fits,
            right_spool: case.right_spool,
            flowing: case.flowing,
        });
        let name = |check: &Check| {
            let value = serde_json::to_value(check).unwrap();
            value["id"].as_str().unwrap().to_owned()
        };
        checks
            .iter()
            .filter(|check| check.level != Level::Ok)
            .map(|check| (name(check), check.level))
            .collect()
    }

    /// The empty plate is always asked, so it closes every expected list.
    fn expect(change: impl FnOnce(&mut Case), lines: &[(&str, Level)]) {
        let mut expected: Vec<_> = lines.iter().map(|(id, l)| ((*id).into(), *l)).collect();
        expected.push(("emptyPlate".into(), Level::Ask));
        assert_eq!(after(change), expected);
    }

    #[test]
    fn the_empty_plate_is_asked_even_when_all_is_well() {
        expect(|_| {}, &[]);
    }

    #[test]
    fn petg_sliced_as_pla_is_blocked() {
        let as_pla = |case: &mut Case| {
            case.sliced.material = "PLA".into();
            case.sliced.nozzle = 220;
            case.sliced.bed = 65;
        };
        expect(as_pla, &[("filament", Level::Block)]);
        // Same family, but heated like something else.
        expect(
            |case| case.sliced.nozzle = 220,
            &[("filament", Level::Block)],
        );
        expect(
            |case| case.sliced.highest_nozzle = 290,
            &[("filament", Level::Block)],
        );
        expect(|case| case.sliced.bed = 90, &[("filament", Level::Block)]);
    }

    #[test]
    fn a_missing_spool_is_blocked() {
        let lines = after(|case| case.spool = None);
        assert!(lines.contains(&("filament".into(), Level::Block)));
        assert!(lines.contains(&("declared".into(), Level::Block)));
    }

    #[test]
    fn a_spool_declared_differently_is_blocked() {
        let block = [("declared", Level::Block)];
        let declare = |material: &str, color: &str| {
            Some(DeclaredSpool {
                material: material.into(),
                color: Some(color.into()),
            })
        };
        expect(
            |case| case.state.as_mut().unwrap().spool = declare("PLA", "F26B1D"),
            &block,
        );
        expect(
            |case| case.state.as_mut().unwrap().spool = declare("PETG", "000000"),
            &block,
        );
        expect(|case| case.state.as_mut().unwrap().spool = None, &block);
    }

    #[test]
    fn another_machine_nozzle_or_plate_is_blocked() {
        let block = [("machine", Level::Block)];
        expect(|case| case.sliced.printer = "Bambu Lab P1S".into(), &block);
        expect(|case| case.sliced.nozzle_diameter = "0.6".into(), &block);
        expect(|case| case.sliced.plate = "Cool Plate".into(), &block);
        expect(
            |case| case.state.as_mut().unwrap().nozzle_diameter = Some(0.2),
            &block,
        );
        expect(
            |case| case.state.as_mut().unwrap().nozzle_diameter = None,
            &block,
        );
    }

    #[test]
    fn a_part_that_does_not_fit_is_blocked() {
        expect(|case| case.fits = false, &[("volume", Level::Block)]);
    }

    #[test]
    fn too_little_filament_only_warns() {
        expect(
            |case| case.spool.as_mut().unwrap().remaining = 5.0,
            &[("quantity", Level::Warn)],
        );
        assert!(!blocked(&[Check {
            subject: Subject::Overhangs,
            level: Level::Warn
        }]));
    }

    #[test]
    fn a_new_spool_must_be_confirmed() {
        expect(
            |case| case.right_spool = false,
            &[("rightSpool", Level::Ask)],
        );
        expect(|case| case.flowing = false, &[("flowing", Level::Ask)]);
    }

    #[test]
    fn a_busy_or_silent_printer_is_blocked() {
        let block = [("printer", Level::Block)];
        expect(|case| case.online = false, &block);
        for phase in [Phase::Printing, Phase::Paused, Phase::Other("X".into())] {
            expect(|case| case.state.as_mut().unwrap().phase = phase, &block);
        }
    }

    #[test]
    fn developer_mode_off_or_unknown_is_said() {
        expect(
            |case| case.state.as_mut().unwrap().developer_mode = DeveloperMode::LooksOff,
            &[("access", Level::Warn)],
        );
        expect(
            |case| case.state.as_mut().unwrap().developer_mode = DeveloperMode::Unknown,
            &[("access", Level::Warn)],
        );
    }

    #[test]
    fn overhangs_without_supports_are_said() {
        expect(
            |case| case.sliced.overhangs = true,
            &[("overhangs", Level::Warn)],
        );
    }

    #[test]
    fn every_material_passes_with_its_own_file() {
        for material in Material::ALL {
            let spool = Spool {
                material,
                ..orange_petg()
            };
            let heat = spool.heat();
            let lines = after(|case| {
                case.sliced.material = material.family().into();
                case.sliced.nozzle = heat.nozzle;
                case.sliced.bed = heat.bed;
                case.sliced.highest_nozzle = heat.nozzle_max;
                case.state.as_mut().unwrap().spool = Some(DeclaredSpool {
                    material: material.family().into(),
                    color: Some(spool.color.clone()),
                });
                case.spool = Some(spool);
            });
            assert_eq!(lines, [("emptyPlate".into(), Level::Ask)], "{material:?}");
        }
    }
}
