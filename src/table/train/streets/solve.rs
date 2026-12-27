mod prizes;
mod sweep;
pub use prizes::PrizeReport;

use super::{MAX_SEATS, MAX_WORK, Node, Plan, STACK};
use crate::table::train::{Limits, Options, Seat, Stop};
use std::sync::atomic::{AtomicBool, Ordering};

/// Average play and exact unilateral responses on the supplied scenarios.
/// Values are changes from before forced posts, in chips for [Plan::solve]
/// or prize units for [Plan::solve_prizes]. Mean gain
/// is a multiplayer diagnostic with no convergence guarantee.
#[derive(Debug, PartialEq)]
pub struct Report {
    pub iterations: u32,
    pub stopped: Stop,
    pub seats: Vec<Seat>,
    pub mean_gain: f64,
    strategy: Vec<f64>,
    values: Vec<f64>,
    rows: Vec<Metric>,
}

/// Borrowed action slices follow [Node::choices] order.
#[derive(Debug, PartialEq)]
pub struct Hand<'a> {
    /// Probability of the acting player's own prior actions.
    pub own_reach: f64,
    /// Compatible chance and other seats' actions, excluding this player's actions.
    /// Can round to zero for subnormal weights. Use action_ev to check availability.
    pub counterfactual_reach: f64,
    pub strategy: &'a [f64],
    /// Conditional net value in the report's units taking each action then resuming average play.
    /// None without counterfactual mass, even if the strategy exists.
    pub action_ev: Option<&'a [f64]>,
    /// Zero-based action against average opponents with optimal continuation.
    /// First maximizing action on ties. None without counterfactual mass.
    pub best_response: Option<usize>,
}

impl Hand<'_> {
    /// Joint probability of the history and this visible key.
    pub fn reach(&self) -> f64 {
        self.own_reach * self.counterfactual_reach
    }
}

impl Report {
    /// Look up a [super::Row::index] from the plan used for this solve.
    pub fn row(&self, index: usize) -> Option<Hand<'_>> {
        let m = self.rows.get(index)?;
        let end = self
            .rows
            .get(index + 1)
            .map_or(self.strategy.len(), |r| r.first);
        Some(Hand {
            own_reach: m.own,
            counterfactual_reach: m.mass / SCALE,
            strategy: &self.strategy[m.first..end],
            action_ev: (m.mass > 0.).then(|| &self.values[m.first..end]),
            best_response: (m.mass > 0.).then_some(m.best),
        })
    }
}

// Exact common power of two gives tiny chance weights headroom through
// opponent actions. It cancels in regret matching and conditional values.
const SCALE: f64 = f64::from_bits((1023 + 256) << 52);

#[derive(Default, Debug, Clone, Copy, PartialEq)]
struct Metric {
    first: usize,
    own: f64,
    mass: f64,
    best: usize,
}

#[derive(Default, Clone, Copy)]
struct Cell {
    regret: f64,
    sum: f64,
    value: f64,
}

#[derive(Default, Clone, Copy)]
struct Flow {
    own: f64,
    mass: f64,
    ev: f64,
    best: f64,
}

struct Job {
    seat: usize,
    cells: Vec<Cell>,
    rows: Vec<Metric>,
    value: Seat,
}

// A depth-first schedule keeps the parent and finished siblings live.
// Descendants reuse the slots of siblings that haven't been visited yet.
#[derive(Clone, Copy)]
enum Step {
    Edge {
        node: usize,
        slot: usize,
        action: usize,
    },
    Leaf {
        node: usize,
        slot: usize,
    },
    Back {
        node: usize,
        slot: usize,
        row: usize,
        cell: usize,
    },
}

#[derive(Default)]
struct Schedule {
    steps: Vec<Step>,
    slots: usize,
    rows: [usize; MAX_SEATS],
    cells: [usize; MAX_SEATS],
}

impl Schedule {
    fn add(&mut self, plan: &Plan, here: Node, slot: usize, cancel: &AtomicBool) -> Option<()> {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        self.slots = self.slots.max(slot + 1);
        let node = here.index();
        if let Some(seat) = here.actor() {
            for (action, (_, child)) in here.choices().enumerate() {
                self.steps.push(Step::Edge { node, slot, action });
                self.add(plan, child, slot + 1 + action, cancel)?;
            }
            self.steps.push(Step::Back {
                node,
                slot,
                row: self.rows[seat],
                cell: self.cells[seat],
            });
            let count = plan.rows(node).unwrap().len();
            self.rows[seat] += count;
            self.cells[seat] += count * here.choices().len();
        } else {
            self.steps.push(Step::Leaf { node, slot });
        }
        Some(())
    }
}

// Empty on the chip path. Tournament utilities are scaled before a sweep
// to leave headroom for the common chance multiplier and regret updates.
struct Payoffs<'a> {
    plan: &'a Plan<'a>,
    prizes: &'a [f64],
    unit: f64,
}

impl Plan<'_> {
    /// Simultaneous DCFR using the [crate::table::train] schedule from t=1.
    /// Freeze current regret matching for all seats. Add one own-reach-weighted
    /// policy per row per round. Evaluate the average at the cap and, for a
    /// target, every 32 rounds. Cancellation returns Ok(None) without a snapshot.
    ///
    /// The additional budget covers the schedule, worker stacks (at most one
    /// per seat), scratch, learned arrays and report. It excludes the plan,
    /// borrowed inputs and runtime/allocator overhead. At most 500 million
    /// node-scenario-seat visits plus action cells across all sweeps.
    pub fn solve(&self, options: Options, cancel: &AtomicBool) -> Result<Option<Report>, String> {
        let limits = Limits {
            threads: options.threads,
            max_iterations: options.max_iterations,
            target: options.target_ticks,
            max_memory_mb: options.max_memory_mb,
        };
        let Some(schedule) = self.prepare(limits, 0, 0, cancel)? else {
            return Ok(None);
        };
        schedule.train(
            Payoffs {
                plan: self,
                prizes: &[],
                unit: 1.,
            },
            limits,
            cancel,
        )
    }

    fn prepare(
        &self,
        options: Limits,
        extra_work: u128,
        extra_bytes: u128,
        cancel: &AtomicBool,
    ) -> Result<Option<Schedule>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if !(1..=16).contains(&options.threads)
            || !(1..=100_000).contains(&options.max_iterations)
            || !(1..=256).contains(&options.max_memory_mb)
            || options.target.is_some_and(|x| !x.is_finite() || x < 0.)
        {
            return Err(
                "Use 1–16 workers, 1–100000 iterations, 1–256 MiB and a finite nonnegative target."
                    .into(),
            );
        }
        // Tree <= 2^18 nodes, <= 2^20 worlds, <= 9 seats and <= 7 actions.
        // Keep products wide until the budget guarantees they fit usize.
        let seats = self.tree.root().committed().len();
        let workers = options.threads.min(seats);
        let nodes = self.nodes.len() as u128;
        let worlds = self.scenarios.len() as u128;
        let t = options.max_iterations as u128;
        let sweeps = if self.stats.rows == 0 {
            1
        } else if options.target.is_some() {
            t + t.div_ceil(32)
        } else {
            t + 1
        };
        let work =
            extra_work + (nodes * worlds * seats as u128 + self.stats.cells as u128) * sweeps;
        if work > MAX_WORK {
            return Err(format!(
                "{work} work units exceed {MAX_WORK}. Reduce iterations, tree or scenarios."
            ));
        }
        let steps = 2 * nodes - 1;
        let fixed = extra_bytes
            + steps * size_of::<Step>() as u128
            + self.stats.cells as u128 * (size_of::<Cell>() + 2 * size_of::<f64>()) as u128
            + self.stats.rows as u128 * 2 * size_of::<Metric>() as u128
            + (workers * (STACK + size_of::<Vec<Flow>>())
                + seats * (size_of::<Job>() + size_of::<Seat>())
                + size_of::<Schedule>()
                + size_of::<Report>()) as u128;
        let check = |bytes: u128| {
            if bytes > (options.max_memory_mb as u128) << 20 {
                return Err(format!(
                    "Training needs at least {bytes} bytes. Reduce the tree or scenarios, or increase the memory budget."
                ));
            }
            Ok(())
        };
        check(fixed)?;
        let mut schedule = Schedule {
            steps: Vec::with_capacity(steps as usize),
            ..Schedule::default()
        };
        if schedule.add(self, self.tree.root(), 0, cancel).is_none() {
            return Ok(None);
        }
        let scratch = worlds * schedule.slots as u128;
        check(fixed + scratch * workers as u128 * size_of::<Flow>() as u128)?;
        Ok(Some(schedule))
    }
}

impl Schedule {
    fn train(
        &self,
        payoffs: Payoffs,
        options: Limits,
        cancel: &AtomicBool,
    ) -> Result<Option<Report>, String> {
        let workers = options.threads.min(payoffs.plan.tree.stacks.len());
        let scratch = payoffs.plan.scenarios.len() * self.slots;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(pool.install(|| self.run(&payoffs, options, workers, scratch, cancel)))
    }

    fn run(
        &self,
        payoffs: &Payoffs,
        options: Limits,
        workers: usize,
        scratch: usize,
        cancel: &AtomicBool,
    ) -> Option<Report> {
        let plan = payoffs.plan;
        let seats = plan.tree.root().committed().len();
        let mut jobs: Vec<_> = (0..seats)
            .map(|seat| Job {
                seat,
                cells: vec![Cell::default(); self.cells[seat]],
                rows: vec![Metric::default(); self.rows[seat]],
                value: Seat::default(),
            })
            .collect();
        let mut buffers = vec![vec![Flow::default(); scratch]; workers];
        let mut policy = vec![0.; plan.stats.cells];
        let mut iterations = 0;
        loop {
            if plan.stats.rows != 0 {
                iterations += 1;
                self.sweep(
                    payoffs,
                    &mut jobs,
                    &mut policy,
                    &mut buffers,
                    Some(iterations),
                    cancel,
                )?;
                if iterations < options.max_iterations
                    && (options.target.is_none() || iterations % 32 != 0)
                {
                    continue;
                }
            }
            self.sweep(payoffs, &mut jobs, &mut policy, &mut buffers, None, cancel)?;
            let mean_gain =
                jobs.iter().map(|j| j.value.gain).sum::<f64>() / seats as f64 * payoffs.unit;
            let stopped = if iterations == 0 {
                Stop::Terminal
            } else if options.target.is_some_and(|target| mean_gain <= target) {
                Stop::Target
            } else if iterations == options.max_iterations {
                Stop::Iterations
            } else {
                continue;
            };
            let mut report = Report {
                iterations,
                stopped,
                mean_gain,
                seats: jobs
                    .iter()
                    .map(|j| Seat {
                        ev: j.value.ev * payoffs.unit,
                        best_response_ev: j.value.best_response_ev * payoffs.unit,
                        gain: j.value.gain * payoffs.unit,
                    })
                    .collect(),
                strategy: policy,
                values: vec![0.; plan.stats.cells],
                rows: vec![Metric::default(); plan.stats.rows],
            };
            for &step in &self.steps {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                if let Step::Back {
                    node, row, cell, ..
                } = step
                {
                    let (b, index) = plan.branch(node).unwrap();
                    let job = &jobs[b.slot / 4];
                    let n = index.starts.len();
                    report.rows[b.row..b.row + n].copy_from_slice(&job.rows[row..row + n]);
                    for (v, c) in report.values[b.cell..b.cell + n * b.width]
                        .iter_mut()
                        .zip(&job.cells[cell..])
                    {
                        *v = c.value * payoffs.unit;
                    }
                }
            }
            return (!cancel.load(Ordering::Relaxed)).then_some(report);
        }
    }
}
