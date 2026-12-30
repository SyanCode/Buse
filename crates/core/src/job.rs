//! A print Buse started, from the click to the last layer.

use buse_printer::state::{Phase, PrinterState};
use buse_slicer::Quality;
use serde::{Deserialize, Serialize};

use crate::plate::Silhouette;
use crate::spool::Spool;
use crate::workspace::Workspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Running,
    Finished,
    Failed,
    Stopped,
    /// It ended while Buse was not looking.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Good,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    #[serde(default)]
    pub id: i64,
    pub title: String,
    /// Milliseconds since 1970.
    pub started: i64,
    pub ended: Option<i64>,
    pub status: Status,
    /// Printed on the simulator. Nothing real came out.
    pub simulated: bool,
    pub spool: Spool,
    pub quality: Quality,
    pub seconds: u32,
    pub grams: f64,
    pub layers: Vec<f64>,
    pub silhouette: Silhouette,
    pub workspace: Workspace,
    pub last_layer: u32,
    /// The printer was seen working on it.
    pub seen: bool,
    /// What the printer said before the start: its phase and the print it named.
    #[serde(skip)]
    pub before: Option<(Phase, Option<String>)>,
    pub stop_asked: bool,
    /// `None` until the question about the first layers is due, then whether it was answered.
    pub sticks: Option<bool>,
    pub photo: bool,
    pub verdict: Option<Verdict>,
    pub reason: String,
}

/// What a new state means for the running job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Moved,
    /// The second layer is done: time to look at how it sticks.
    SecondLayer,
    Ended(Status),
}

impl Job {
    pub fn follow(&mut self, state: &PrinterState) -> Step {
        let ours = state.job.as_deref() == Some(self.title.as_str());
        if ours && state.phase.is_active() {
            let first_time = !self.seen;
            self.seen = true;
            // While the bed heats, the layer can still be the one of the previous print.
            let layer = match state.phase {
                Phase::Preparing => 0,
                _ => state.layer.unwrap_or(0),
            };
            let moved = layer != self.last_layer;
            self.last_layer = layer;
            if self.sticks.is_none() && layer >= 3 {
                self.sticks = Some(false);
                return Step::SecondLayer;
            }
            return if moved || first_time {
                Step::Moved
            } else {
                Step::Nothing
            };
        }
        // Until the printer takes it, its state is still about the previous print. A failure that
        // was not there before the start is about this one, even if no work was seen.
        let failed_at_once = ours
            && state.phase == Phase::Failed
            && self.before.as_ref().is_some_and(|(phase, name)| {
                *phase != Phase::Failed || name.as_deref() != Some(self.title.as_str())
            });
        if !self.seen && !failed_at_once {
            return Step::Nothing;
        }
        Step::Ended(match state.phase {
            Phase::Finished if ours => Status::Finished,
            Phase::Failed if ours && self.stop_asked => Status::Stopped,
            Phase::Failed if ours => Status::Failed,
            Phase::Idle if self.stop_asked => Status::Stopped,
            Phase::Other(_) => return Step::Nothing,
            _ => Status::Unknown,
        })
    }

    /// How much filament went through, in grams.
    pub fn used(&self) -> f64 {
        match self.status {
            Status::Finished => self.grams,
            _ => {
                let share = f64::from(self.last_layer) / self.layers.len().max(1) as f64;
                self.grams * share.min(1.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use buse_printer::status::DeveloperMode;

    use super::*;
    use crate::spool::tests::orange_petg;

    fn job() -> Job {
        Job {
            id: 1,
            title: "Crochet".into(),
            started: 0,
            ended: None,
            status: Status::Running,
            simulated: false,
            spool: orange_petg(),
            quality: Quality::Normal,
            seconds: 60,
            grams: 10.0,
            layers: vec![0.2, 0.4, 0.6, 0.8],
            silhouette: Silhouette::default(),
            workspace: Workspace::default(),
            last_layer: 0,
            seen: false,
            before: None,
            stop_asked: false,
            sticks: None,
            photo: false,
            verdict: None,
            reason: String::new(),
        }
    }

    fn state(phase: Phase, title: &str, layer: u32) -> PrinterState {
        PrinterState {
            phase,
            nozzle: Some(200.0),
            nozzle_target: None,
            bed: None,
            bed_target: None,
            nozzle_diameter: None,
            layer: Some(layer),
            total_layers: None,
            percent: None,
            remaining_minutes: None,
            job: Some(title.into()),
            spool: None,
            light: None,
            error: None,
            developer_mode: DeveloperMode::Unknown,
        }
    }

    #[test]
    fn the_previous_print_does_not_end_the_new_one() {
        let mut job = job();
        let old = state(Phase::Finished, "Crochet", 4);
        assert_eq!(job.follow(&old), Step::Nothing);
        assert_eq!(
            job.follow(&state(Phase::Preparing, "Crochet", 4)),
            Step::Moved
        );
        assert_eq!(job.last_layer, 0);
        assert_eq!(job.follow(&old), Step::Ended(Status::Finished));
    }

    #[test]
    fn a_failure_right_after_the_start_is_not_missed() {
        let failed = state(Phase::Failed, "Crochet", 0);
        let mut job = job();
        job.before = Some((Phase::Idle, None));
        assert_eq!(job.clone().follow(&failed), Step::Ended(Status::Failed));
        // The same failure was already there: it is about the print before.
        job.before = Some((Phase::Failed, Some("Crochet".into())));
        assert_eq!(job.follow(&failed), Step::Nothing);
    }

    #[test]
    fn the_question_comes_once_after_the_second_layer() {
        let mut job = job();
        for (layer, step) in [
            (1, Step::Moved),
            (2, Step::Moved),
            (3, Step::SecondLayer),
            (3, Step::Nothing),
            (4, Step::Moved),
        ] {
            assert_eq!(job.follow(&state(Phase::Printing, "Crochet", layer)), step);
        }
    }

    #[test]
    fn endings_are_told_apart() {
        let end = |phase, title, stop_asked| {
            let mut job = job();
            job.follow(&state(Phase::Printing, "Crochet", 2));
            job.stop_asked = stop_asked;
            job.follow(&state(phase, title, 2))
        };
        let ended = Step::Ended;
        assert_eq!(end(Phase::Failed, "Crochet", false), ended(Status::Failed));
        assert_eq!(end(Phase::Failed, "Crochet", true), ended(Status::Stopped));
        assert_eq!(end(Phase::Idle, "Crochet", false), ended(Status::Unknown));
        assert_eq!(end(Phase::Printing, "Autre", false), ended(Status::Unknown));
        assert_eq!(end(Phase::Other("X".into()), "", false), Step::Nothing);
    }

    #[test]
    fn a_stopped_print_only_uses_what_was_printed() {
        let mut job = job();
        job.last_layer = 1;
        job.status = Status::Stopped;
        assert!((job.used() - 2.5).abs() < 1e-9);
        job.status = Status::Finished;
        assert!((job.used() - 10.0).abs() < 1e-9);
    }
}
