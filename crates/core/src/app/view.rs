//! Everything the window shows, in one value.

use buse_slicer::engine::{self, VERSION};
use buse_slicer::settings::{self, SETTINGS};
use buse_slicer::{Material, Quality};
use serde_json::{Value, json};

use super::prepare::quality_name;
use super::{App, Failure, State};
use crate::job::Job;
use crate::plate;

const SLENDER: f32 = 4.0;

impl App {
    /// What never changes while the program runs: materials, qualities and settings.
    pub fn catalogue(&self) -> Value {
        let materials: Vec<_> = Material::ALL
            .into_iter()
            .map(|material| {
                json!({ "id": material, "family": material.family(), "heat": material.heat() })
            })
            .collect();
        let qualities: serde_json::Map<_, _> = Quality::ALL
            .into_iter()
            .map(|quality| (quality_name(quality), json!(settings::defaults(quality))))
            .collect();
        json!({
            "materials": materials,
            "qualities": qualities,
            "settings": *SETTINGS,
            "volume": plate::VOLUME,
            "engine": { "version": VERSION, "size": engine::download_size() },
            "version": env!("CARGO_PKG_VERSION"),
        })
    }

    pub fn view(&self) -> Result<Value, Failure> {
        let history: Vec<_> = self.jobs()?.iter().rev().map(summary).collect();
        let calls = self.store().calls()?;
        let state = self.state();
        Ok(json!({
            "preferences": state.preferences,
            "printer": printer(&state),
            "search": {
                "running": state.searching,
                "found": state.search.as_ref().map(|found| {
                    found.iter().map(|printer| json!({
                        "serial": printer.serial,
                        "host": printer.host,
                        "name": printer.name,
                        "a1Mini": printer.model.as_deref().map(|model| model == "N1"),
                    })).collect::<Vec<_>>()
                }),
            },
            "engine": {
                "ready": state.engine.path.is_some(),
                "ours": state.engine.ours,
                "path": state.engine.path,
                "received": state.engine.received,
                "error": state.engine.error,
            },
            "spools": state.spools,
            "mounted": state.mounted,
            "plate": {
                "items": state.workspace.items.iter().map(|item| json!({
                    "id": item.id,
                    "name": item.name,
                    "model": item.model,
                    "transform": item.transform,
                    "size": item.bounds.size(),
                    "fits": plate::fits(&item.bounds),
                })).collect::<Vec<_>>(),
                "quality": state.workspace.quality,
                "hold": state.workspace.hold,
                "changes": state.workspace.changes(),
                "source": state.workspace.source,
                "canRestore": state.previous.is_some(),
                "file": state.file.as_ref().map(|file| json!({
                    "name": file.name,
                    "plates": file.project.plates.len(),
                    "plate": file.plate,
                    "material": file.project.material,
                    "ignoredCode": file.project.ignored_code,
                    "ignoredParts": file.project.ignored_parts,
                })),
            },
            "slicing": {
                "since": state.slicing.since,
                "error": state.slicing.error,
                "others": state.slicing.others,
                "result": state.slicing.ready.as_ref().map(|ready| json!({
                    "seconds": ready.sliced.seconds,
                    "grams": ready.sliced.grams,
                    "layers": ready.sliced.layers.len(),
                    "height": ready.sliced.layers.last(),
                    "nozzle": ready.sliced.nozzle,
                    "bed": ready.sliced.bed,
                    "overhangs": ready.sliced.overhangs,
                    "supports": ready.sliced.supports,
                })),
            },
            "checks": state.checks(),
            "checking": state.gate.is_some(),
            "launch": state.launch,
            "printing": Self::is_printing(&state),
            "job": state.job.as_ref().map(|job| {
                let mut shown = summary(job);
                shown["layers"] = json!(job.layers);
                shown["silhouette"] = json!(job.silhouette);
                shown["sticks"] = json!(job.sticks);
                shown
            }),
            "asked": state.asked,
            "history": history,
            "calls": calls,
        }))
    }

    pub(crate) fn printer_view(&self) -> Value {
        printer(&self.state())
    }

    /// Whether a part is tall for its base, and could come off the plate.
    pub(crate) fn is_slender(&self) -> bool {
        self.state().workspace.items.iter().any(|item| {
            let [width, depth, height] = item.bounds.size();
            height > SLENDER * width.min(depth)
        })
    }
}

fn printer(state: &State) -> Value {
    let Some(connection) = &state.connection else {
        return Value::Null;
    };
    json!({
        "serial": connection.printer.serial,
        "host": connection.printer.host,
        "simulated": connection.simulator.is_some(),
        "link": connection.update.link,
        "heardAt": connection.heard_at,
        "state": connection.update.state,
        "cameraError": state.camera_error,
    })
}

pub(crate) fn summary(job: &Job) -> Value {
    json!({
        "id": job.id,
        "title": job.title,
        "started": job.started,
        "ended": job.ended,
        "status": job.status,
        "simulated": job.simulated,
        "spool": job.spool,
        "quality": job.quality,
        "changes": job.workspace.changes(),
        "seconds": job.seconds,
        "grams": job.grams,
        "lastLayer": job.last_layer,
        "layerCount": job.layers.len(),
        "photo": job.photo,
        "verdict": job.verdict,
        "reason": job.reason,
    })
}
