use super::{Decision, Removal, Restricted};
use crate::{
    Solution, Spot, Stop,
    navigation::{CompactInfo, Method, Solved, distribution::Distribution},
    postflop::{CompactEstimate, Progress, sharing::Mode, update::Method as TrainingMethod},
};
use chop_solver::solve::NodeReport;
use std::sync::atomic::AtomicBool;

/// A single measured profile of the edited game. Best responses and gains
/// use only surviving actions. They do not measure the cost of removing sizes.
/// The private navigator supports distribution queries but cannot be saved
/// or used as an ordinary solve of the wider source.
#[derive(Debug)]
pub struct RestrictedSolution<'a> {
    source: &'a Spot,
    removed: Vec<Removal<'a>>,
    solved: Solved,
}

impl<'a> Restricted<'a> {
    /// Quote this edited game under its original limits. Use
    /// [CompactEstimate::fits_with_reports] for [Self::solve_compact].
    /// No worker pool, learned arrays or report buffers are allocated.
    pub fn estimate_compact(
        &self,
        method: impl Into<TrainingMethod>,
        sharing: Mode,
        cancel: &AtomicBool,
    ) -> Result<CompactEstimate, String> {
        self.projection.quote(method.into(), sharing, cancel)
    }

    /// Retrain both seats from the street start using only the retained
    /// actions. Later streets keep their original menus. Run off the UI
    /// thread. Cancellation discards the run. A deadline can return the last
    /// complete measurement. An empty edit list also honors existing locks.
    ///
    /// ```
    /// use wsolver::{navigation::Tree, postflop::{sharing::Mode, update::Schedule}};
    /// let tree = Tree::new(wsolver::from_json(wsolver::DEMO.as_bytes())?)?;
    /// let game = tree.restrict(&[tree.removal(&[], 0, "bet:10")?])?;
    /// let cancel = false.into();
    /// let quote = game.estimate_compact(Schedule::Stock, Mode::Suits, &cancel)?;
    /// assert!(quote.fits_with_reports());
    /// let result = game.solve_compact(Schedule::Stock, Mode::Suits, &cancel, |_| {})?;
    /// let reply = result.decision(&["check"])?;
    /// assert_eq!(result.reports()[reply.index].player, 1);
    /// assert_eq!(result.distribution(reply.index)?.unwrap().probability, 1.);
    /// # Ok::<(), String>(())
    /// ```
    pub fn solve_compact(
        self,
        method: impl Into<TrainingMethod>,
        sharing: Mode,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<RestrictedSolution<'a>, String> {
        // Retain the unscaled navigation identity and drop the inspection template.
        let tree = self.layout.into_tree();
        let (quote, result) = self
            .projection
            .train(method.into(), sharing, cancel, notify)?;
        let outcome = result.outcome;
        let progress = outcome.progress;
        let info = CompactInfo {
            schedule: quote.method,
            requested: quote.requested,
            storage: quote.storage,
            payload_bytes: quote.payload_bytes,
            physical_payload_bytes: quote.physical_payload_bytes,
            estimated_bytes: outcome.estimated_bytes,
            progress,
        };
        let solution = Solution {
            stopped: outcome.stopped,
            iterations: progress.iterations,
            exploitability_pct: progress.exploitability_pct,
            seconds: progress.seconds,
            tree_nodes: quote.physical_nodes,
            nodes: result.nodes,
            root_values: None,
        };
        tree.check_actions(&solution)?;
        tree.check_compact_rows(&solution, cancel)?;
        let estimate = info.estimate(quote.physical_nodes, self.projection.source.max_memory_mb);
        Ok(RestrictedSolution {
            source: self.projection.source,
            removed: self.removed,
            solved: Solved {
                tree,
                solution,
                estimate,
                method: Method::Compact(info),
                opening: None,
            },
        })
    }
}

impl<'a> RestrictedSolution<'a> {
    /// The original wide input, before applying [Self::removed].
    pub fn source_spot(&self) -> &'a Spot {
        self.source
    }

    pub fn removed(&self) -> &[Removal<'a>] {
        &self.removed
    }

    /// All surviving starting-street decisions in report order.
    pub fn decisions(&self) -> &[Decision] {
        self.solved.tree().decisions()
    }

    pub fn decision(&self, line: &[&str]) -> Result<&Decision, String> {
        self.solved.tree().decision(line)
    }

    /// Original weights, own reaches and conditional net action EVs.
    /// An unplayed move can have a value. Missing EV means no compatible
    /// opponent reach. Use [Self::distribution] to check public reach.
    pub fn reports(&self) -> &[NodeReport] {
        &self.solved.solution().nodes
    }

    /// Both players' conditional hand shares, or None for an unreachable line.
    pub fn distribution(&self, index: usize) -> Result<Option<Distribution<'_>>, String> {
        self.solved.distribution(index)
    }

    pub fn stopped(&self) -> Stop {
        self.solved.solution().stopped
    }

    /// Method, realized storage, report-inclusive charge and measured progress.
    pub fn info(&self) -> &CompactInfo {
        let Method::Compact(info) = self.solved.method() else {
            unreachable!()
        };
        info
    }
}

#[test]
fn a_raise_can_survive_at_only_one_bet_size() -> Result<(), String> {
    use crate::{navigation::Tree, postflop::update::Schedule};
    let mut spot: Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.river.bet = vec![50., 100.];
    spot.river.raise_chips = vec![20.];
    spot.raise_cap = 1;
    spot.allin_threshold = 1.;
    spot.max_iterations = 1;
    let tree = Tree::new(spot)?;
    let cut = tree.removal(&["bet:5"], 1, "raise:20")?;
    let game = tree.restrict(&[cut])?;
    let result = game.solve_compact(Schedule::Stock, Mode::Physical, &false.into(), |_| {})?;
    let reply = result.decision(&["bet:5"])?;
    let queens = &result.reports()[reply.index].combos[0];
    assert_eq!(queens.strategy, [0.5, 0.5]);
    assert_eq!(queens.ev, [Some(0.), Some(5.)]);
    assert!(result.decision(&["bet:5", "raise:20"]).is_err());
    assert_eq!(result.decision(&["bet:10", "raise:20"])?.player, 0);
    Ok(())
}
