use super::super::prizes::{PrizeEvaluator, PrizeReport};
use super::{Method, Order, Plan, Report, Schedule, Stop, TrainEstimate, TrainOptions};
use std::{sync::atomic::AtomicBool, time::Duration};

/// Controls for a single solve in regular tournament prizes.
/// Defaults to a fixed horizon since the payout scale is game-specific.
#[derive(Clone, Copy, Debug)]
pub struct PrizeTrainOptions<M = Schedule> {
    /// From 1 to 100,000 complete rounds.
    pub max_iterations: u32,
    pub schedule: M,
    /// Absolute mean unilateral gain in payout units, finite and nonnegative.
    /// Some checks every 32 rounds and at the end. None measures only at the end.
    pub target_gain: Option<f64>,
    /// Soft deadline after a complete round. Always measure the final average.
    pub time_limit: Option<Duration>,
    /// Combined layout, retained prices and solve budget, capped at [crate::MAX_SOLVE_MIB] MiB.
    pub max_bytes: usize,
    /// Training and measurements only, capped at two billion work units.
    pub max_work: u64,
}

impl PrizeTrainOptions {
    /// Select a standard or predictive rule without changing the limits, target or deadline.
    pub fn with_method(self, method: impl Into<Method>) -> PrizeTrainOptions<Method> {
        PrizeTrainOptions {
            max_iterations: self.max_iterations,
            schedule: method.into(),
            target_gain: self.target_gain,
            time_limit: self.time_limit,
            max_bytes: self.max_bytes,
            max_work: self.max_work,
        }
    }
}

impl Default for PrizeTrainOptions {
    fn default() -> Self {
        let base = TrainOptions::default();
        Self {
            max_iterations: base.max_iterations,
            schedule: base.schedule,
            target_gain: None,
            time_limit: None,
            max_bytes: base.max_bytes,
            max_work: base.max_work,
        }
    }
}

/// Both gains and their mean are present only on measured rounds.
#[derive(Clone, Copy, Debug)]
pub struct PrizeProgress {
    pub iterations: u32,
    pub elapsed: Duration,
    /// Separate OOP and IP improvements in prize units.
    pub gains: Option<[f64; 2]>,
    pub mean_gain: Option<f64>,
}

#[derive(Debug)]
pub struct PrizeSolution {
    /// Own-reach-weighted average in the bound game's row and action order.
    pub strategy: Vec<f64>,
    /// Measured average profile, with prize changes relative to before the hand.
    pub report: PrizeReport,
    /// Arithmetic mean of the two unilateral gains in payout units.
    pub mean_gain: f64,
    pub iterations: u32,
    pub evaluations: u32,
    pub elapsed: Duration,
    pub stopped: Stop,
}

impl PrizeEvaluator<'_> {
    fn plan(&self, options: PrizeTrainOptions<impl Into<Method>>, order: Order) -> Plan<&Self> {
        Plan {
            utility: self,
            order,
            max_iterations: options.max_iterations,
            method: options.schedule.into(),
            target: options.target_gain,
            score: |_, seats| {
                let sum = seats[0].gain + seats[1].gain;
                let mean = sum * 0.5;
                if sum > 0. && mean == 0. {
                    return Err("Rescale prizes to represent the mean gain.");
                }
                Ok(mean)
            },
            time_limit: options.time_limit,
            max_bytes: options.max_bytes,
            max_work: options.max_work.min(super::MAX_WORK),
            extra_bytes: self.retained_bytes() + size_of::<PrizeSolution>() - size_of::<Report>(),
        }
    }

    /// Full cost of [Self::train] including retained prices. Preparation and
    /// cache construction are budgeted once by the caller before training.
    pub fn train_estimate(
        &self,
        options: PrizeTrainOptions<impl Into<Method>>,
    ) -> Result<TrainEstimate, String> {
        self.game
            .training_cost(self.plan(options, Order::Simultaneous))
    }

    /// Full cost of [Self::train_alternating] including the OOP refresh.
    pub fn train_alternating_estimate(
        &self,
        options: PrizeTrainOptions<impl Into<Method>>,
    ) -> Result<TrainEstimate, String> {
        self.game
            .training_cost(self.plan(options, Order::Alternating))
    }

    /// Both seats update against the same frozen profile. Regrets use each
    /// seat's cached terminal prize changes with the common binary scales of
    /// [Self::evaluate]. Zero positive regret, prediction or average mass
    /// gives uniform play. Use [PrizeTrainOptions::with_method] for forecasts.
    /// The measured gains describe separate deviations in a general-sum game.
    /// Training does not guarantee convergence.
    ///
    /// Measured changes and gains must fit in f64 payout units. Update rounds
    /// keep the evaluator's internal scales until the average is measured.
    /// See [crate::equity::omaha::postflop::Prepared::prizes] for a river example.
    ///
    /// The callback runs synchronously on a private worker after each round
    /// (once at zero for a terminal start). Cancellation discards the run
    /// and returns Ok(None). If the callback exhausts the deadline, the
    /// final measurement is in the solution without a second notification.
    pub fn train(
        &self,
        options: PrizeTrainOptions<impl Into<Method>>,
        cancel: &AtomicBool,
        notify: impl FnMut(PrizeProgress) + Send,
    ) -> Result<Option<PrizeSolution>, String> {
        self.train_ordered(self.plan(options, Order::Simultaneous), cancel, notify)
    }

    /// Like [Self::train], with IP responding to the refreshed OOP policy.
    /// Each seat averages its own pre-update play once per complete round.
    pub fn train_alternating(
        &self,
        options: PrizeTrainOptions<impl Into<Method>>,
        cancel: &AtomicBool,
        notify: impl FnMut(PrizeProgress) + Send,
    ) -> Result<Option<PrizeSolution>, String> {
        self.train_ordered(self.plan(options, Order::Alternating), cancel, notify)
    }

    fn train_ordered(
        &self,
        plan: Plan<&Self>,
        cancel: &AtomicBool,
        mut notify: impl FnMut(PrizeProgress) + Send,
    ) -> Result<Option<PrizeSolution>, String> {
        let result = self
            .game
            .solve(plan, cancel, |iterations, elapsed, measured| {
                notify(PrizeProgress {
                    iterations,
                    elapsed,
                    gains: measured.map(|(seats, _)| seats.map(|s| s.gain)),
                    mean_gain: measured.map(|(_, score)| score),
                });
            })?;
        Ok(result.map(|r| PrizeSolution {
            strategy: r.strategy,
            report: PrizeReport::new(r.data, r.seats),
            mean_gain: r.score,
            iterations: r.iterations,
            evaluations: r.evaluations,
            elapsed: r.elapsed,
            stopped: r.stopped,
        }))
    }
}
