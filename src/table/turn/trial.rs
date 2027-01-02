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

#[derive(Clone, Copy, Debug)]
pub struct MethodScore {
    /// Index into the solver's METHODS registry.
    pub index: usize,
    pub rounds: u32,
    /// Best-response gap as a percentage of this turn's starting pot.
    pub gap_pct: f64,
    /// Probability over all compatible deals at the root.
    pub checks: f64,
    /// Elapsed learning and final evaluation time, excluding the shared setup.
    pub elapsed: std::time::Duration,
}

impl Trial {
    /// Fit each registered method from scratch at a common horizon. Each
    /// candidate drops before the next starts. A canceled batch returns
    /// false and leaves any previously delivered rows with the caller.
    pub fn compare_methods(
        &self,
        rounds: u32,
        bytes: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
        mut deliver: impl FnMut(MethodScore),
    ) -> Result<bool, &'static str> {
        use crate::{postflop::update::METHODS, table::Action};
        let root = self.plan.tree().root();
        let actor = root.actor().ok_or("Choose a turn with a decision.")?;
        let check = root
            .choices()
            .position(|(a, _)| a == Action::Check)
            .ok_or("Choose a turn with an opening check.")?;
        let hands = self.plan.runouts().chance().hands()[actor];
        let check_start = self.plan.actions(0, None)?.start + check * hands.len();
        let pot = f64::from(self.plan.chips().pot);
        for (index, &(method, _, _)) in METHODS.iter().enumerate() {
            let opts = Options {
                method,
                rounds,
                check_every: 0,
                target: None,
                bytes,
            };
            let started = std::time::Instant::now();
            let Some(fit) = self.train(opts, pool, stop, |_| {})? else {
                return Ok(false);
            };
            let elapsed = started.elapsed();
            let checks = hands
                .iter()
                .zip(&fit.strategy()[check_start..])
                .map(|(hand, &p)| hand.probability * p)
                .sum();
            deliver(MethodScore {
                index,
                rounds: fit.rounds(),
                gap_pct: 100. * fit.evaluation().gap() / pot,
                checks,
                elapsed,
            });
        }
        Ok(true)
    }
}
