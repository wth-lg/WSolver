use super::super::Schedule;
use super::{Prepared, Report, Sweep, gap, pool};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const CHECK: u32 = 32;
const MAX_BYTES: usize = 512 << 20;
const MAX_WORK: u64 = 2_000_000_000;

/// Additional controls for a single solve. Workers come from the prepared layout.
#[derive(Clone, Copy, Debug)]
pub struct TrainOptions {
    /// Planned horizon, from 1 to 100,000 complete rounds.
    pub max_iterations: u32,
    pub schedule: Schedule,
    /// Mean unilateral gain as a percentage of starting pot. Check every
    /// 32 rounds and at the end. None measures only at the end.
    pub target_pct: Option<f64>,
    /// Soft deadline checked after complete rounds. Always finish the
    /// first round and evaluate the last average. Use cancellation to abort.
    pub time_limit: Option<Duration>,
    pub max_bytes: usize,
    pub max_work: u64,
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
    /// Excludes the borrowed tree and deals, callback and runtime/allocator overhead.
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

impl Cell {
    pub(super) fn update(&mut self, d: Discount, delta: f64, reach: f64) {
        let keep = if self.regret > 0. {
            d.positive
        } else {
            d.negative
        };
        self.regret = self.regret * keep + delta;
        self.sum = self.sum * d.average + reach;
    }
}

#[derive(Clone, Copy)]
pub(super) struct Discount {
    positive: f64,
    negative: f64,
    average: f64,
}

impl Discount {
    // Same exponents as postflop::update, keeping all coefficients in f64.
    fn new(options: TrainOptions, t: u32) -> Self {
        let t = f64::from(t);
        let u = t / f64::from(options.max_iterations);
        let (alpha, beta, gamma) = match options.schedule {
            Schedule::Stock => (1.5, 0., 3.),
            Schedule::Hs15 | Schedule::Hs30 => {
                let initial = if matches!(options.schedule, Schedule::Hs15) {
                    15.
                } else {
                    30.
                };
                (1. + 3. * u, -1. - 2. * u, initial - 5. * u)
            }
        };
        let keep = |x: f64| 1. / (1. + t.powf(-x));
        Self {
            positive: keep(alpha),
            negative: keep(beta),
            average: (t / (t + 1.)).powf(gamma),
        }
    }
}

#[derive(Clone, Copy)]
enum Order {
    Simultaneous,
    Alternating,
}

enum Profile {
    Current,
    UpdatedOop,
    Average,
}

impl Prepared<'_> {
    /// Project the full horizon before any training allocations, even when
    /// over budget. A terminal start only pays for a single evaluation.
    pub fn train_estimate(&self, options: TrainOptions) -> Result<TrainEstimate, String> {
        if !(1..=100_000).contains(&options.max_iterations)
            || options.target_pct.is_some_and(|p| !p.is_finite() || p < 0.)
            || options.time_limit.is_some_and(|d| d.is_zero())
        {
            return Err(
                "Use 1–100000 rounds, a finite nonnegative target and a positive time limit."
                    .into(),
            );
        }
        let s = self.stats();
        let rounds = if s.rows == 0 {
            0
        } else {
            options.max_iterations
        };
        let evaluations = if rounds > 0 && options.target_pct.is_some() {
            rounds.div_ceil(CHECK)
        } else {
            1
        };
        // Prepared bounds one sweep to at most 500 million node-world
        // visits and cells. Widen before multiplying by the horizon.
        let per_sweep =
            2 * (self.tree.node_count() as u64 * self.deals.worlds().len() as u64 + s.cells as u64);
        let work = per_sweep * u64::from(rounds + evaluations);
        let total_bytes = s.total_bytes + size_of::<Solution>() - size_of::<Report>()
            + s.cells * size_of::<Cell>();
        Ok(TrainEstimate {
            evaluations,
            work,
            total_bytes,
        })
    }

    /// Full-horizon cost for [Self::train_alternating]. Reuse the same policy
    /// buffer, charging for an extra node scan and each refreshed OOP cell.
    pub fn train_alternating_estimate(
        &self,
        options: TrainOptions,
    ) -> Result<TrainEstimate, String> {
        let mut cost = self.train_estimate(options)?;
        if self.stats().rows != 0 {
            let refresh = self.nodes.len() as u64 + self.split.cell as u64;
            cost.work += refresh * u64::from(options.max_iterations);
        }
        Ok(cost)
    }

    /// Both seats regret-match the same frozen profile on rounds t=1..=T.
    /// Before adding current counterfactual regrets, multiply prior regrets
    /// by 1/(1+t^(-x)), using α for positive and β otherwise. Discount the
    /// previous strategy sum by (t/(t+1))^γ, then add own reach times that
    /// frozen policy once per visible row. Zero totals use uniform play.
    /// The evaluator's common power-of-two chance scale also scales all
    /// regrets. It cancels in regret matching and leaves rare deals intact.
    ///
    /// Stock uses (1.5, 0, 3). For HS-15/30 let u=t/T with T fixed at
    /// max_iterations even on early stop. Use α=1+3u, β=−1−2u and
    /// γ=15−5u or γ=30−5u, respectively (HS-DCFR, Eq. 4).
    /// All updates use f64. The measured gap concerns only this finite game.
    ///
    /// Hard limits are 512 MiB and two billion work units. The callback
    /// runs synchronously on a private worker after each complete round
    /// (once at zero for a terminal start). Return promptly to avoid delays.
    /// Cancellation returns Ok(None) and discards the run.
    pub fn train(
        &self,
        options: TrainOptions,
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
        options: TrainOptions,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress) + Send,
    ) -> Result<Option<Solution>, String> {
        self.train_ordered(Order::Alternating, options, cancel, notify)
    }

    fn train_ordered(
        &self,
        order: Order,
        options: TrainOptions,
        cancel: &AtomicBool,
        mut notify: impl FnMut(Progress) + Send,
    ) -> Result<Option<Solution>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let cost = match order {
            Order::Simultaneous => self.train_estimate(options)?,
            Order::Alternating => self.train_alternating_estimate(options)?,
        };
        if cost.work > options.max_work.min(MAX_WORK) {
            return Err(format!(
                "{} training work units exceed budget. Reduce rounds, ranges or choices.",
                cost.work
            ));
        }
        if cost.total_bytes > options.max_bytes.min(MAX_BYTES) {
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
        let mut report = Report::empty(self.stats());
        let mut strategy = self.uniform();
        let result = pool(self.stats())?.install(|| {
            let mut sweep = Sweep::new(self, &mut report, cancel);
            for (pass, len) in sweep
                .passes
                .iter_mut()
                .zip([self.split.cell, strategy.len() - self.split.cell])
            {
                pass.learning = vec![Cell::default(); len];
            }
            let mut evaluations = 0;
            let terminal = self.stats().rows == 0;
            let rounds = if terminal {
                0..=0
            } else {
                1..=options.max_iterations
            };
            for t in rounds {
                if t > 1 {
                    sweep.freeze(self, &mut strategy, Profile::Current, cancel)?;
                }
                if t > 0 {
                    let discount = Some(Discount::new(options, t));
                    match order {
                        Order::Simultaneous => {
                            sweep.run(&strategy, discount)?;
                        }
                        Order::Alternating => {
                            sweep.passes[0].run(&strategy, &mut sweep.buffers[0], discount)?;
                            sweep.freeze(self, &mut strategy, Profile::UpdatedOop, cancel)?;
                            sweep.passes[1].run(&strategy, &mut sweep.buffers[1], discount)?;
                        }
                    }
                }
                let mut measure = || {
                    sweep.freeze(self, &mut strategy, Profile::Average, cancel)?;
                    evaluations += 1;
                    sweep.run(&strategy, None)
                };
                let last = terminal || expired() || t == options.max_iterations;
                let check = options.target_pct.is_some() && t.is_multiple_of(CHECK);
                let mut seats = (last || check).then(&mut measure).transpose()?;
                let gap_pct = seats.map(|values| gap(self, values));
                notify(Progress {
                    iterations: t,
                    elapsed: start.elapsed(),
                    gap_pct,
                });
                if cancel.load(Ordering::Relaxed) {
                    return Err("Cancelled.");
                }
                // A checkpoint or its callback can consume the remaining time.
                let deadline = expired();
                if deadline && seats.is_none() {
                    seats = Some(measure()?);
                }
                if let Some(seats) = seats {
                    let stopped = if terminal {
                        Stop::Terminal
                    } else if options
                        .target_pct
                        .is_some_and(|limit| gap(self, seats) <= limit)
                    {
                        Stop::Target
                    } else if t == options.max_iterations {
                        Stop::Iterations
                    } else if deadline {
                        Stop::Deadline
                    } else {
                        continue;
                    };
                    return Ok((seats, t, evaluations, stopped));
                }
            }
            unreachable!("the final round always measures the average")
        });
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let (seats, iterations, evaluations, stopped) = result?;
        report.finish(self, seats);
        Ok(Some(Solution {
            strategy,
            report,
            iterations,
            evaluations,
            elapsed: start.elapsed(),
            stopped,
        }))
    }
}

impl Sweep<'_> {
    fn freeze(
        &self,
        game: &Prepared<'_>,
        policy: &mut [f64],
        profile: Profile,
        cancel: &AtomicBool,
    ) -> Result<(), &'static str> {
        for b in game.nodes.iter().flatten() {
            let seat = b.slot / 3;
            if matches!(profile, Profile::UpdatedOop) && seat != 0 {
                continue;
            }
            let start = b.first.cell;
            let local = if seat == 0 {
                start
            } else {
                start - game.split.cell
            };
            let src = &self.passes[seat].learning[local..];
            let n = game.indexes[b.slot].groups.len() * b.width;
            for (row, cells) in policy[start..][..n]
                .chunks_exact_mut(b.width)
                .zip(src.chunks_exact(b.width))
            {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Cancelled.");
                }
                let mut sum = 0.;
                for (p, c) in row.iter_mut().zip(cells) {
                    *p = if matches!(profile, Profile::Average) {
                        c.sum
                    } else {
                        c.regret.max(0.)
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
