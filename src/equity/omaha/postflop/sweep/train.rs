use super::super::{Method, Schedule, available_bytes};
use super::{Chips, Prepared, Report, Rows, Sweep, Utility, Value, gap, pool};
use crate::postflop::update::{Prediction, Regret};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

mod prizes;
pub use prizes::{PrizeProgress, PrizeSolution, PrizeTrainOptions};

const CHECK: u32 = 32;
const MAX_WORK: u64 = 2_000_000_000;

/// Additional controls for a single solve. Workers come from the prepared layout.
#[derive(Clone, Copy, Debug)]
pub struct TrainOptions<M = Schedule> {
    /// Planned horizon, from 1 to 100,000 complete rounds.
    pub max_iterations: u32,
    pub schedule: M,
    /// Mean unilateral gain as a percentage of starting pot. Check every
    /// 32 rounds and at the end. None measures only at the end.
    pub target_pct: Option<f64>,
    /// Soft deadline checked after complete rounds. Always finish the
    /// first round and evaluate the last average. Use cancellation to abort.
    pub time_limit: Option<Duration>,
    /// Payload budget excluding the borrowed deal plan. Local plans must
    /// also fit together with training inside [crate::MAX_SOLVE_MIB].
    pub max_bytes: usize,
    /// Charge for all planned rounds and checks, even if play stops early.
    /// Above two billion units, also set a soft [Self::time_limit] to opt in.
    pub max_work: u64,
}

impl TrainOptions {
    /// Select a standard or predictive rule without changing the limits, target or deadline.
    pub fn with_method(self, method: impl Into<Method>) -> TrainOptions<Method> {
        TrainOptions {
            max_iterations: self.max_iterations,
            schedule: method.into(),
            target_pct: self.target_pct,
            time_limit: self.time_limit,
            max_bytes: self.max_bytes,
            max_work: self.max_work,
        }
    }
}

impl Default for TrainOptions {
    fn default() -> Self {
        Self {
            max_iterations: 256,
            schedule: Schedule::Stock,
            target_pct: Some(0.1),
            time_limit: None,
            max_bytes: 256 << 20,
            max_work: 500_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrainEstimate {
    /// Maximum number of full average-profile measurements.
    pub evaluations: u32,
    /// Two node-world traversals plus two units per cell per update or measurement.
    /// Alternating also scans the nodes and refreshes OOP cells once per round.
    pub work: u64,
    /// Prepared layout, worker stacks, scratch, learned arrays and returned output.
    /// Prize training includes the retained evaluator and terminal cache.
    /// Excludes borrowed inputs, callback and runtime/allocator overhead.
    pub total_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Terminal,
    Target,
    Iterations,
    Deadline,
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub iterations: u32,
    pub elapsed: Duration,
    /// Some only when the average was measured on this round.
    pub gap_pct: Option<f64>,
}

#[derive(Debug)]
pub struct Solution {
    /// Average policy in [super::super::Row::cells] order.
    pub strategy: Vec<f64>,
    /// Exact evaluation of this average on the prepared game.
    pub report: Report,
    pub iterations: u32,
    pub evaluations: u32,
    pub elapsed: Duration,
    pub stopped: Stop,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Cell {
    regret: f64,
    sum: f64,
}

#[derive(Clone, Copy)]
pub(super) enum Discount {
    Standard((Regret<f64>, f64)),
    Predictive(Prediction<f64>),
}

impl Cell {
    pub(super) fn update(&mut self, d: Discount, delta: f64, reach: f64) -> Option<f64> {
        let (rule, average) = match d {
            Discount::Standard(factors) => factors,
            Discount::Predictive(w) => {
                self.regret = (self.regret * w.observed + delta).max(0.);
                self.sum = self.sum * w.average + reach;
                return Some((w.next * self.regret + w.lambda * delta).max(0.));
            }
        };
        self.regret = match rule {
            Regret::Clipped(keep) => (self.regret * keep + delta).max(0.),
            Regret::Signed { positive, negative } => {
                let keep = if self.regret > 0. { positive } else { negative };
                self.regret * keep + delta
            }
        };
        self.sum = self.sum * average + reach;
        None
    }
}

#[derive(Clone, Copy)]
enum Order {
    Simultaneous,
    Alternating,
}

#[derive(Clone, Copy)]
enum Profile {
    Current,
    Updated(usize),
    Average,
}

// Both trainers use the same horizon and checkpoint policy. The objective
// supplies a score in the same units as its own stopping target.
#[derive(Clone, Copy)]
struct Plan<U> {
    utility: U,
    order: Order,
    max_iterations: u32,
    method: Method,
    target: Option<f64>,
    score: fn(&Prepared<'_>, [Value; 2]) -> Result<f64, &'static str>,
    time_limit: Option<Duration>,
    max_bytes: usize,
    max_work: u64,
    extra_bytes: usize,
}

struct Outcome {
    strategy: Vec<f64>,
    data: Rows,
    seats: [Value; 2],
    score: f64,
    iterations: u32,
    evaluations: u32,
    elapsed: Duration,
    stopped: Stop,
}

impl<M: Into<Method>> TrainOptions<M> {
    fn plan(self, order: Order) -> Plan<Chips> {
        Plan {
            utility: Chips,
            order,
            max_iterations: self.max_iterations,
            method: self.schedule.into(),
            target: self.target_pct,
            score: |game, seats| Ok(gap(game, seats)),
            time_limit: self.time_limit,
            max_bytes: self.max_bytes,
            max_work: if self.time_limit.is_some() {
                self.max_work
            } else {
                self.max_work.min(MAX_WORK)
            },
            extra_bytes: size_of::<Solution>() - size_of::<Report>(),
        }
    }
}

fn cost(
    s: super::super::Estimate,
    nodes: usize,
    worlds: usize,
    oop: usize,
    options: Plan<impl Utility>,
) -> Result<TrainEstimate, String> {
    if !(1..=100_000).contains(&options.max_iterations)
        || options.target.is_some_and(|p| !p.is_finite() || p < 0.)
        || options.time_limit.is_some_and(|d| d.is_zero())
    {
        return Err(
            "Use 1–100000 rounds, a finite nonnegative target and a positive time limit.".into(),
        );
    }
    let rounds = if s.rows == 0 {
        0
    } else {
        options.max_iterations
    };
    let evaluations = if rounds > 0 && options.target.is_some() {
        rounds.div_ceil(CHECK)
    } else {
        1
    };
    // Projecting a long run must not wrap an oversized game into budget.
    let per_sweep = 2 * (nodes as u128 * worlds as u128 + s.cells as u128);
    let mut work = per_sweep * u128::from(rounds + evaluations);
    if matches!(options.order, Order::Alternating) {
        let refresh = nodes as u128 + oop as u128;
        work += refresh * u128::from(rounds);
    }
    let work = u64::try_from(work).map_err(|_| "Too many Omaha training work units.")?;
    let total_bytes = s
        .cells
        .checked_mul(size_of::<Cell>())
        .and_then(|v| v.checked_add(s.total_bytes))
        .and_then(|v| v.checked_add(options.extra_bytes))
        .ok_or("Omaha training exceeds addressable memory.")?;
    Ok(TrainEstimate {
        evaluations,
        work,
        total_bytes,
    })
}

impl super::super::Estimate {
    pub(in crate::equity::omaha::postflop) fn chip_cost(
        self,
        nodes: usize,
        worlds: usize,
        oop: usize,
        options: TrainOptions<impl Into<Method>>,
        order: super::super::navigation::UpdateOrder,
    ) -> Result<TrainEstimate, String> {
        use super::super::navigation::UpdateOrder;
        let order = match order {
            UpdateOrder::Alternating => Order::Alternating,
            UpdateOrder::Simultaneous => Order::Simultaneous,
        };
        cost(self, nodes, worlds, oop, options.plan(order))
    }
}

impl Prepared<'_> {
    /// Project the full horizon before any training allocations, even when
    /// over budget. A terminal start only pays for a single evaluation.
    pub fn train_estimate(
        &self,
        options: TrainOptions<impl Into<Method>>,
    ) -> Result<TrainEstimate, String> {
        self.training_cost(options.plan(Order::Simultaneous))
    }

    fn training_cost(&self, options: Plan<impl Utility>) -> Result<TrainEstimate, String> {
        cost(
            self.stats(),
            self.nodes.len(),
            self.deals.worlds().len(),
            self.split.cell,
            options,
        )
    }

    /// Full-horizon cost for [Self::train_alternating]. Reuse the same policy
    /// buffer, charging for an extra node scan and each refreshed OOP cell.
    pub fn train_alternating_estimate(
        &self,
        options: TrainOptions<impl Into<Method>>,
    ) -> Result<TrainEstimate, String> {
        self.training_cost(options.plan(Order::Alternating))
    }

    /// Both seats regret-match the same frozen profile on rounds t=1..=T.
    /// Apply the selected rule once per seat, adding own reach times the frozen
    /// policy once per visible row. Zero totals use uniform play. The
    /// evaluator's common power-of-two chance scale also scales all regrets.
    /// It cancels in regret matching and leaves rare deals intact.
    /// All updates use f64. The measured gap concerns only this finite game.
    /// [TrainOptions::with_method] also accepts a [super::super::Predictive]
    /// rule. It replaces positive regret with the last forecast when selecting
    /// play. The returned strategy still averages actual pre-update play.
    ///
    /// [crate::MAX_SOLVE_MIB] MiB is the local ceiling. For a longer chip solve,
    /// raise [TrainOptions::max_work] and set [TrainOptions::time_limit].
    /// Untimed solves remain capped at two billion work units.
    /// The callback runs synchronously on a private worker after each complete round
    /// (once at zero for a terminal start). Return promptly to avoid delays.
    /// Cancellation returns Ok(None) and discards the run.
    pub fn train(
        &self,
        options: TrainOptions<impl Into<Method>>,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress) + Send,
    ) -> Result<Option<Solution>, String> {
        self.train_ordered(Order::Simultaneous, options, cancel, notify)
    }

    /// Like [Self::train], but OOP updates against current IP, then IP
    /// updates against the new OOP policy. Each seat averages its own
    /// pre-update play once. Only complete rounds can trigger progress,
    /// measurement or a deadline stop. The two updates run serially,
    /// while average-profile evaluation can still use both workers.
    pub fn train_alternating(
        &self,
        options: TrainOptions<impl Into<Method>>,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress) + Send,
    ) -> Result<Option<Solution>, String> {
        self.train_ordered(Order::Alternating, options, cancel, notify)
    }

    fn train_ordered(
        &self,
        order: Order,
        options: TrainOptions<impl Into<Method>>,
        cancel: &AtomicBool,
        mut notify: impl FnMut(Progress) + Send,
    ) -> Result<Option<Solution>, String> {
        let result = self.solve(
            options.plan(order),
            cancel,
            |iterations, elapsed, measured| {
                notify(Progress {
                    iterations,
                    elapsed,
                    gap_pct: measured.map(|(_, score)| score),
                });
            },
        )?;
        Ok(result.map(|r| Solution {
            strategy: r.strategy,
            report: Report::new(self, r.data, r.seats),
            iterations: r.iterations,
            evaluations: r.evaluations,
            elapsed: r.elapsed,
            stopped: r.stopped,
        }))
    }

    fn solve(
        &self,
        options: Plan<impl Utility>,
        cancel: &AtomicBool,
        mut notify: impl FnMut(u32, Duration, Option<([Value; 2], f64)>) + Send,
    ) -> Result<Option<Outcome>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let cost = self.training_cost(options)?;
        if cost.work > options.max_work {
            return Err(format!(
                "{} training work units exceed budget. Reduce rounds, ranges or choices.",
                cost.work
            ));
        }
        if cost.total_bytes > options.max_bytes.min(available_bytes(self.deals)) {
            return Err(format!(
                "Training requires {} bytes. Reduce ranges or choices.",
                cost.total_bytes
            ));
        }
        let start = Instant::now();
        let expired = || {
            options
                .time_limit
                .is_some_and(|limit| start.elapsed() >= limit)
        };
        let mut data = Rows::empty(self.stats());
        let mut strategy = self.uniform();
        let result = pool(self.stats())?.install(|| {
            let mut sweep = Sweep::new(self, &mut data, cancel, options.utility);
            for (pass, len) in sweep
                .passes
                .iter_mut()
                .zip([self.split.cell, strategy.len() - self.split.cell])
            {
                pass.learning = vec![Cell::default(); len];
                pass.predictive = matches!(options.method, Method::Predictive(_));
            }
            let mut evaluations = 0;
            let terminal = self.stats().rows == 0;
            let rounds = if terminal {
                0..=0
            } else {
                1..=options.max_iterations
            };
            let mut refresh = Profile::Current;
            for t in rounds {
                if t > 1 {
                    sweep.freeze(self, &mut strategy, refresh, cancel)?;
                }
                if t > 0 {
                    let discount = Some(match options.method {
                        Method::Standard(s) => {
                            Discount::Standard(s.coefficients(t, options.max_iterations)?)
                        }
                        Method::Predictive(p) => Discount::Predictive(p.weights(t)),
                    });
                    match options.order {
                        Order::Simultaneous => {
                            sweep.run(&strategy, discount)?;
                        }
                        Order::Alternating => {
                            sweep.passes[0].run(&strategy, &mut sweep.buffers[0], discount)?;
                            sweep.freeze(self, &mut strategy, Profile::Updated(0), cancel)?;
                            sweep.passes[1].run(&strategy, &mut sweep.buffers[1], discount)?;
                            // IP alone has changed since the mid-round refresh.
                            refresh = Profile::Updated(1);
                        }
                    }
                }
                let mut measure = || -> Result<_, &'static str> {
                    sweep.freeze(self, &mut strategy, Profile::Average, cancel)?;
                    evaluations += 1;
                    let seats = sweep.measure(&strategy)?;
                    Ok((seats, (options.score)(self, seats)?))
                };
                let last = terminal || expired() || t == options.max_iterations;
                let check = options.target.is_some() && t.is_multiple_of(CHECK);
                let mut measured = (last || check).then(&mut measure).transpose()?;
                notify(t, start.elapsed(), measured);
                if cancel.load(Ordering::Relaxed) {
                    return Err("Cancelled.");
                }
                // A checkpoint or its callback can consume the remaining time.
                let deadline = expired();
                if deadline && measured.is_none() {
                    measured = Some(measure()?);
                }
                if let Some((seats, score)) = measured {
                    let stopped = if terminal {
                        Stop::Terminal
                    } else if options.target.is_some_and(|limit| score <= limit) {
                        Stop::Target
                    } else if t == options.max_iterations {
                        Stop::Iterations
                    } else if deadline {
                        Stop::Deadline
                    } else {
                        // Measurement replaced both players' live policies with averages.
                        refresh = Profile::Current;
                        continue;
                    };
                    return Ok((seats, score, t, evaluations, stopped));
                }
            }
            unreachable!("the final round always measures the average")
        });
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let (seats, score, iterations, evaluations, stopped) = result?;
        Ok(Some(Outcome {
            strategy,
            data,
            seats,
            score,
            iterations,
            evaluations,
            elapsed: start.elapsed(),
            stopped,
        }))
    }
}

impl<U: Utility> Sweep<'_, U> {
    fn freeze(
        &self,
        game: &Prepared<'_>,
        policy: &mut [f64],
        profile: Profile,
        cancel: &AtomicBool,
    ) -> Result<(), &'static str> {
        if game.betting.locks.is_empty() {
            self.fill::<false>(game, policy, profile, cancel)
        } else {
            self.fill::<true>(game, policy, profile, cancel)
        }
    }

    fn fill<const LOCKS: bool>(
        &self,
        game: &Prepared<'_>,
        policy: &mut [f64],
        profile: Profile,
        cancel: &AtomicBool,
    ) -> Result<(), &'static str> {
        for b in game.nodes.iter().flatten() {
            // Forced checks always keep their initial probability of one.
            if b.width == 1 {
                continue;
            }
            let seat = b.slot / 3;
            if matches!(profile, Profile::Updated(player) if seat != player) {
                continue;
            }
            let start = b.first.cell;
            let local = if seat == 0 {
                start
            } else {
                start - game.split.cell
            };
            let pass = &self.passes[seat];
            let n = game.indexes[b.slot].groups.len() * b.width;
            for (i, row) in policy[start..][..n].chunks_exact_mut(b.width).enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Cancelled.");
                }
                // A lock applies to both current and average strategy,
                // even at a row with zero accumulated reach.
                if LOCKS && pass.fixed(b.first.row + i) {
                    continue;
                }
                let mut sum = 0.;
                let first = local + i * b.width;
                for (a, p) in row.iter_mut().enumerate() {
                    *p = if matches!(profile, Profile::Average) {
                        pass.learning[first + a].sum
                    } else if pass.predictive {
                        pass.forecast(first + a)
                    } else {
                        pass.learning[first + a].regret.max(0.)
                    };
                    sum += *p;
                }
                if sum > 0. {
                    for p in row {
                        *p /= sum;
                    }
                } else {
                    row.fill(1. / b.width as f64);
                }
            }
        }
        Ok(())
    }
}
