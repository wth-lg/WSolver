//! Reuse the complete public game while fitting another policy.
//! Trials start from zero and use the original history precision.
use super::{AtomicBool, Ordering, Solution, ThreadPool};
use crate::{
    postflop::update::METHODS,
    table::{
        Action,
        turn::{MethodScore, Options, Progress},
    },
};

impl Solution {
    /// A new fit plus the original average strategy, values and replies.
    /// All turn plans and private ranges stay shared. Like the first
    /// budget, this excludes the UI, metadata and allocator overhead.
    pub fn comparison_bytes(&self) -> usize {
        let saved = self
            .report
            .seats
            .iter()
            .map(|s| s.by_hand.len() + s.reply.len())
            .sum::<usize>();
        self.game.budget().required(self.compact())
            + size_of_val(self.strategy())
            + saved * size_of::<f64>()
    }

    /// Fit a fresh strategy while keeping this solution available.
    /// Include both in the requested memory limit. Drop a previous
    /// comparison before starting another with the same allowance.
    pub fn trial(
        &self,
        mut opts: Options,
        pool: &ThreadPool,
        stop: &AtomicBool,
        progress: impl FnMut(Progress),
    ) -> Result<Option<Solution>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if self.comparison_bytes() > opts.bytes {
            return Err("Allow more memory for the second policy or use a smaller game.");
        }
        opts.bytes = self.game.budget().required(self.compact());
        if self.compact() {
            self.game.train_compact(opts, pool, stop, progress)
        } else {
            self.game.train(opts, pool, stop, progress)
        }
    }

    /// Keep a small report after dropping the second learned strategy.
    /// Weigh the opening check by the full joint distribution of hands,
    /// including the conditioning imposed by a limited choice of turns.
    pub fn method_score(&self, elapsed: std::time::Duration) -> MethodScore {
        let root = self.game.tree().root();
        let actor = root.actor().expect("validated flop decision");
        let hands = self.game.hands()[actor];
        let row = self.game.rows[0].as_ref().unwrap();
        let check = root
            .choices()
            .position(|(a, _)| a == Action::Check)
            .expect("no outstanding flop bet");
        let base = row.cells.start + check * hands.len();
        let checks = hands
            .iter()
            .zip(&self.policy[base..])
            .map(|(h, p)| h.probability * p)
            .sum();
        MethodScore {
            index: METHODS.iter().position(|m| m.0 == self.method()).unwrap(),
            rounds: self.rounds(),
            gap_pct: self.report.gap() * 100. / f64::from(self.game.chips().pot),
            checks,
            elapsed,
        }
    }
}
