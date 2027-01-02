//! A second fit at the same public turn. Both solutions share all
//! private cards and runouts. Neither one supplies the other's strategy.
use super::{AtomicBool, Options, Plan, Progress, Solution, ThreadPool};
use crate::table::streets::Sizes;
use std::sync::Arc;

pub struct Trial {
    plan: Arc<Plan>,
    retained: usize,
}

impl Solution {
    fn policy_bytes(&self) -> usize {
        let saved = self
            .evaluation()
            .seats
            .iter()
            .map(|seat| seat.by_hand.len() + seat.reply.len())
            .sum::<usize>();
        size_of_val(self.strategy()) + saved * size_of::<f64>()
    }

    /// Policy, private values and any cached showdown table kept while
    /// another tree uses the same initial deal. Subtract this reservation
    /// from the training budget for a new Plan::prepare_again study.
    pub fn retained_bytes(&self) -> usize {
        self.policy_bytes() + self.plan().cost().checkdown
    }

    /// None trains a new method or horizon on exactly the same tree.
    /// A replacement menu uses live betting order (0 acts first).
    /// It must specify both streets and can omit bets on the river.
    pub fn trial(&self, sizes: Option<&Sizes>) -> Result<Trial, &'static str> {
        let base = self.plan();
        let (plan, cache) = if let Some(s) = sizes {
            let alt = Plan::new(Arc::clone(base.runouts()), base.chips(), s)?;
            if alt.tree().root().actor().is_none() {
                return Err("Choose a turn with a decision.");
            }
            (Arc::new(alt), base.cost().checkdown)
        } else {
            (Arc::clone(base), 0)
        };
        let retained = cache + self.policy_bytes();
        Ok(Trial { plan, retained })
    }
}

impl Trial {
    /// The second training payload plus the first saved policy, private
    /// values and any separate checkdown table. Count shared cards once.
    /// As for Plan::training_bytes this excludes UI and metadata.
    pub fn bytes(&self) -> usize {
        self.retained + self.plan.training_bytes()
    }
    pub fn train(
        &self,
        mut opts: Options,
        pool: &ThreadPool,
        stop: &AtomicBool,
        progress: impl FnMut(Progress),
    ) -> Result<Option<Solution>, &'static str> {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(None);
        }
        if opts.bytes < self.bytes() {
            return Err("Allow more training memory to keep both solves or reduce the bet sizes.");
        }
        opts.bytes -= self.retained;
        self.plan.train(opts, pool, stop, progress)
    }
}
