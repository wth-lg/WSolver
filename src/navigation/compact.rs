mod live;
#[cfg(target_os = "macos")]
pub mod local;
pub use live::{CompactSession, CompactStep};

use super::{OpeningTarget, Solved, Tree, card_name, parse_board, parse_range};
#[cfg(test)]
use crate::postflop::update::Schedule;
use crate::{
    Estimate, Solution, Stop,
    postflop::{
        Progress, Trainer, frequency::Update, sharing::Mode, update::Method as TrainingMethod,
    },
};
use chop_solver::{cells::Storage, solve::NodeReport};
use std::sync::atomic::{AtomicBool, Ordering};

/// Solver that produced a navigable result. Version 1 snapshots are native.
#[derive(Clone, Copy, Debug)]
pub enum Method {
    Native,
    Compact(CompactInfo),
}

/// Compact training measurements for the returned checkpoint.
#[derive(Clone, Copy, Debug)]
pub struct CompactInfo {
    /// The full training rule, including the specific predictor when used.
    pub schedule: TrainingMethod,
    pub requested: Mode,
    /// Physical when no suit symmetry can be used, even if requested.
    pub storage: Mode,
    /// Bytes for regrets, strategy sums and any prediction table.
    pub payload_bytes: usize,
    /// Bytes those arrays would need without suit sharing.
    pub physical_payload_bytes: usize,
    /// Trainer's logical peak including reports. See [Trainer::estimated_bytes].
    pub estimated_bytes: usize,
    /// Includes both players' profile values, best responses and gains.
    pub progress: Progress,
}

impl CompactInfo {
    pub(super) fn estimate(&self, tree_nodes: usize, budget_mb: usize) -> Estimate {
        let mib = |bytes: usize| bytes as f64 / (1 << 20) as f64;
        Estimate {
            tree_nodes,
            cells_mb: mib(self.payload_bytes),
            total_mb: mib(self.estimated_bytes),
            fits: self.estimated_bytes <= budget_mb << 20,
            seconds_per_iteration: self.progress.seconds / f64::from(self.progress.iterations),
        }
    }
}

impl Tree {
    /// Train this street once with a standard schedule or a local predictor.
    /// Sharing is independent of the native `Spot::isomorphism` setting. The
    /// input spot and decision indices stay with the returned solution.
    ///
    /// Starting-street locks restrict which suits can share storage and constrain
    /// both best responses. The gap measures only permitted deviations.
    /// Locked results cannot be saved as snapshots.
    /// No rake. For fixed-river fees use [crate::river::Trainer::run_raked].
    /// Run off the UI thread. Cancellation discards the run. A deadline can
    /// return the last complete measurement, with elapsed time through that
    /// checkpoint. Use this method again to train a [Solved::next_spot].
    pub fn solve_compact(
        self,
        schedule: impl Into<TrainingMethod>,
        sharing: Mode,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Solved, String> {
        self.solve_compact_inner(schedule, sharing, cancel, notify, false)
    }

    /// One-shot [Self::solve_compact] using [Trainer::run_guarded].
    /// When OOP alone rules out the target, some intermediate checks omit
    /// IP and the callback. Only complete measurements can stop at target
    /// or become the returned solution, including at a deadline.
    pub fn solve_compact_guarded(
        self,
        schedule: impl Into<TrainingMethod>,
        sharing: Mode,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Solved, String> {
        self.solve_compact_inner(schedule, sharing, cancel, notify, true)
    }

    /// Train both players with a deal-weighted target for one opening action.
    /// `target` is a fraction from 0 to 1. The actor chooses which hands make
    /// up that share. The original spot stays unchanged. Both the stopping
    /// gap and callback refer to deviations that maintain the constraint.
    /// See [Trainer::run_frequency] for the supported games.
    ///
    /// ```
    /// use wsolver::{navigation::Tree, postflop::{sharing::Mode, update::Schedule}};
    /// let tree = Tree::new(wsolver::from_json(wsolver::DEMO.as_bytes())?)?;
    /// let game = tree.solve_frequency("bet:10", 0.5, Schedule::Stock, Mode::Physical,
    ///                                 &false.into(), |_| {})?;
    /// let rate = game.opening_rate().unwrap();
    /// assert!((rate.achieved - 0.5).abs() < 1e-6);
    /// assert!(game.compact_snapshot().is_err());
    /// # Ok::<(), String>(())
    /// ```
    pub fn solve_frequency(
        self,
        key: &str,
        target: f64,
        schedule: impl Into<TrainingMethod>,
        sharing: Mode,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Solved, String> {
        self.solve_frequency_with(
            OpeningTarget {
                key,
                target,
                update: Update::Regret,
            },
            schedule,
            sharing,
            cancel,
            notify,
        )
    }

    /// As in [Self::solve_frequency], with a choice of update at the root.
    /// All other decisions continue to use `schedule`.
    pub fn solve_frequency_with(
        self,
        opening: OpeningTarget<'_>,
        schedule: impl Into<TrainingMethod>,
        sharing: Mode,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Solved, String> {
        let trainer = self.compact_trainer(sharing, cancel)?;
        let schedule = schedule.into();
        let storage = trainer.storage_mode();
        let payload = trainer.payload_bytes();
        let run = trainer.run_frequency_with(
            opening.key,
            opening.target,
            schedule,
            opening.update,
            cancel,
            notify,
        )?;
        let mut solved =
            self.finish_compact(run.report, schedule, sharing, storage, payload, cancel)?;
        solved.opening = Some(super::OpeningRate {
            column: run.column,
            update: run.update,
            target: run.target,
            achieved: run.achieved,
        });
        Ok(solved)
    }

    fn compact_trainer(&self, sharing: Mode, cancel: &AtomicBool) -> Result<Trainer, String> {
        self.check_compact_input()?;
        let spot = self.spot().clone();
        match sharing {
            Mode::Physical => Trainer::new(spot, cancel),
            Mode::Suits => Trainer::with_suit_sharing(spot, cancel),
        }
    }

    fn solve_compact_inner(
        self,
        schedule: impl Into<TrainingMethod>,
        sharing: Mode,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
        guarded: bool,
    ) -> Result<Solved, String> {
        let trainer = self.compact_trainer(sharing, cancel)?;
        self.run_compact(trainer, schedule.into(), sharing, cancel, notify, guarded)
    }

    pub(crate) fn run_compact(
        self,
        trainer: Trainer,
        schedule: TrainingMethod,
        sharing: Mode,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
        guarded: bool,
    ) -> Result<Solved, String> {
        let storage = trainer.storage_mode();
        let payload = trainer.payload_bytes();
        let result = if guarded {
            trainer.run_guarded_with_reports(schedule, cancel, notify)?
        } else {
            trainer.run_with_reports(schedule, cancel, notify)?
        };
        self.finish_compact(result, schedule, sharing, storage, payload, cancel)
    }

    fn finish_compact(
        self,
        result: crate::postflop::ReportedOutcome,
        schedule: TrainingMethod,
        sharing: Mode,
        storage: Mode,
        payload: usize,
        cancel: &AtomicBool,
    ) -> Result<Solved, String> {
        let payload_bytes = schedule.learned_bytes(payload)?;
        let outcome = result.outcome;
        let physical = outcome.layout.estimate();
        let progress = outcome.progress;
        let info = CompactInfo {
            schedule,
            requested: sharing,
            storage,
            payload_bytes,
            physical_payload_bytes: schedule.learned_bytes(physical.payload_bytes)?,
            estimated_bytes: outcome.estimated_bytes,
            progress,
        };
        self.compact_result(
            info,
            physical.physical_nodes,
            outcome.stopped,
            result.nodes,
            cancel,
        )
    }

    fn check_compact_input(&self) -> Result<(), String> {
        if self.spot.storage != Storage::F32 {
            return Err("Choose f32 storage for compact training or solve in native mode.".into());
        }
        if self.spot.root_values {
            return Err("Turn off root_values or use native mode for per-hand root values.".into());
        }
        Ok(())
    }

    fn compact_result(
        self,
        info: CompactInfo,
        tree_nodes: usize,
        stopped: Stop,
        nodes: Vec<NodeReport>,
        cancel: &AtomicBool,
    ) -> Result<Solved, String> {
        let estimate = info.estimate(tree_nodes, self.spot.max_memory_mb);
        let progress = info.progress;
        let solution = Solution {
            stopped,
            iterations: progress.iterations,
            exploitability_pct: progress.exploitability_pct,
            seconds: progress.seconds,
            tree_nodes,
            nodes,
            root_values: None,
        };
        self.check_actions(&solution)?;
        self.check_compact_rows(&solution, cancel)?;
        Ok(Solved {
            tree: self,
            solution,
            estimate,
            method: Method::Compact(info),
            opening: None,
        })
    }

    // Uniformly tiny inputs may have been rescaled in the trainer's layout.
    // Distribution and play must see the caller's exact hands in every report.
    pub(super) fn check_compact_rows(
        &self,
        solution: &Solution,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let board = parse_board(&self.spot.board)?;
        for (seat, text) in [&self.spot.oop_range, &self.spot.ip_range]
            .into_iter()
            .enumerate()
        {
            let hands: Vec<_> = parse_range(text, &board)?
                .iter()
                .map(|h| (h.cards.map(card_name).concat(), h.weight))
                .collect();
            for node in solution.nodes.iter().filter(|n| n.player == seat) {
                if cancel.load(Ordering::Relaxed) {
                    return Err("postflop training cancelled".into());
                }
                let width = node.actions.len();
                if node.combos.len() != hands.len()
                    || node
                        .combos
                        .iter()
                        .zip(&hands)
                        .any(|(row, (cards, weight))| {
                            row.cards != *cards
                                || row.weight != *weight
                                || row.strategy.len() != width
                                || row.ev.len() != width
                        })
                {
                    return Err(
                        "compact report does not match the starting hands or action columns".into(),
                    );
                }
            }
        }
        Ok(())
    }
}

#[test]
fn compact_preserves_original_weights_and_cannot_write_a_native_snapshot() -> Result<(), String> {
    let mut spot: crate::Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.oop_range = "KhKs:2e-10,3d3s:1e-10".into();
    spot.max_iterations = 1;
    let tree = Tree::new(spot)?;
    let index = tree.decision(&["bet:10"])?.index;
    let solved = tree.solve_compact(Schedule::Stock, Mode::Physical, &false.into(), |_| {})?;
    assert!(matches!(solved.method(), Method::Compact(_)));
    assert_eq!(solved.tree().spot().oop_range, "KhKs:2e-10,3d3s:1e-10");
    let deals = solved.distribution(index)?.unwrap();
    assert_eq!(deals.hands[0][0].combo.weight, 1e-10);
    // Facing a uniform bet, queens beat one third of the betting range.
    assert!((deals.hands[0][0].probability - 1. / 3.).abs() < 1e-12);
    assert!(
        solved.solution().nodes[index].combos[0].ev[1]
            .unwrap()
            .abs()
            < 1e-5
    );
    assert!(solved.snapshot().unwrap_err().contains("Save spot"));
    Ok(())
}

#[test]
fn compact_reopens_a_rare_bluff_and_rejects_excessive_joint_skew() -> Result<(), String> {
    let mut spot: crate::Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.oop_range = "KhKs,3d3s:1e-15".into();
    spot.ip_range = "KhQs,QhQs:0.25".into();
    spot.max_iterations = 1;
    let solved = Tree::new(spot.clone())?.solve_compact(
        Schedule::Hs30,
        Mode::Suits,
        &false.into(),
        |_| {},
    )?;
    let bytes = solved.compact_snapshot()?;
    let saved = Tree::new(spot.clone())?.restore_compact(&bytes, Schedule::Hs30, Mode::Suits)?;
    assert_eq!(saved.compact_snapshot()?, bytes);
    let nodes = &saved.solution().nodes;
    assert_eq!(nodes[0].combos[0].weight, 1e-15);
    // Kh blocks the only value bet, so calling wins the pot and the bet.
    let reply = &nodes[saved.tree().decision(&["bet:10"])?.index];
    let bluff_catcher = reply
        .combos
        .iter()
        .find(|h| h.cards.contains("Kh"))
        .unwrap();
    assert!((bluff_catcher.ev[1].unwrap() - 20.).abs() < 1e-5);

    spot.ip_range = "KhQs,QhQs:1e-10".into();
    assert!(Trainer::new(spot, &false.into()).is_err());
    Ok(())
}

#[test]
fn a_forced_fold_keeps_the_call_value_out_of_the_gain() -> Result<(), String> {
    let mut spot: crate::Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.locks = crate::from_json(
        br#"[
        {"line":[],"strategy":{"check":1}},
        {"line":[],"hands":"3s3d","strategy":{"check":0.75,"bet:10":0.25}},
        {"line":["check"],"strategy":{"check":1}},
        {"line":["bet:10"],"strategy":{"fold":1}}
    ]"#,
    )?;
    let solved =
        Tree::new(spot)?.solve_compact(Schedule::Stock, Mode::Suits, &false.into(), |_| {})?;
    let Method::Compact(info) = solved.method() else {
        unreachable!()
    };
    assert_eq!(info.progress.ev, [6.25, 3.75]);
    assert_eq!(info.progress.gain, [0.; 2]);
    let facing = solved.tree().decision(&["bet:10"])?;
    let reply = &solved.solution().nodes[facing.index];
    assert_eq!(reply.opponent_reach, 0.125);
    assert_eq!(reply.combos[0].strategy, [1., 0.]);
    assert_eq!(reply.combos[0].ev, [Some(0.), Some(20.)]);
    assert!(solved.compact_snapshot().is_err());
    Ok(())
}
