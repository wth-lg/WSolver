mod evaluate;
mod prizes;
mod sweep;
pub use evaluate::Evaluation;
pub(in crate::table::train) use evaluate::write_row;
pub use prizes::PrizeReport;

use super::{Branch, Grouped, Index, Key, MAX_SEATS, MAX_WORK, Node, Plan, STACK, group::Groups};
use crate::table::train::{Limits, Options, Seat, Stop};
use std::sync::atomic::{AtomicBool, Ordering};

/// Average play and exact unilateral responses on the supplied scenarios.
/// Values are changes from before forced posts, in chips for [Plan::solve]
/// or prize units for [Plan::solve_prizes] and [Plan::solve_field]. Mean gain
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
    /// Net value in the report's units after each action and then the reported policy.
    /// None without counterfactual mass, even if the strategy exists.
    pub action_ev: Option<&'a [f64]>,
    /// Zero-based best response with optimal continuation against the reported opponents.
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
        hand(index, &self.rows, &self.strategy, &self.values)
    }
}

fn hand<'a>(
    index: usize,
    rows: &[Metric],
    strategy: &'a [f64],
    values: &'a [f64],
) -> Option<Hand<'a>> {
    let m = rows.get(index)?;
    let end = rows.get(index + 1).map_or(strategy.len(), |r| r.first);
    Some(Hand {
        own_reach: m.own,
        counterfactual_reach: m.mass / SCALE,
        strategy: &strategy[m.first..end],
        action_ev: (m.mass > 0.).then(|| &values[m.first..end]),
        best_response: (m.mass > 0.).then_some(m.best),
    })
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
        base: usize,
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
            let super::Entry::Leaf(base) = plan.nodes[node] else {
                unreachable!("a terminal owns a payoff block")
            };
            self.steps.push(Step::Leaf { base, slot });
        }
        Some(())
    }
}

// Empty on the chip path. Tournament utilities are scaled before a sweep
// to leave headroom for the common chance multiplier and regret updates.
struct Payoffs<'a> {
    plan: &'a Plan<'a>,
    groups: Option<&'a Groups>,
    prizes: &'a [f64],
    // Prize lookups include inactive field rows. Jobs only visit the dealt prefix.
    stride: usize,
    unit: f64,
}

impl<'a> Payoffs<'a> {
    fn cash(plan: &'a Plan<'a>, groups: Option<&'a Groups>) -> Self {
        Self {
            plan,
            groups,
            prizes: &[],
            stride: plan.tree.stacks.len(),
            unit: 1.,
        }
    }

    fn worlds(&self) -> usize {
        self.groups
            .map_or(self.plan.scenarios.len(), |g| g.worlds.len())
    }

    fn branch(&self, node: usize) -> (Branch, &Index<Key>) {
        let (b, raw) = self.plan.branch(node).unwrap();
        (
            b,
            self.groups
                .map_or(raw, |g| g.indexes[b.slot].as_ref().unwrap()),
        )
    }
}

struct Budget {
    threads: usize,
    max_memory_mb: usize,
    sweeps: u128,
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
        self.chips(options, None, cancel)
    }

    /// Like [Self::solve], combining only identical private tuples, ordered
    /// public cards through the last decision anywhere in the tree and full
    /// finish orders (including folds and ties). Probabilities are summed with
    /// compensation, without renormalizing. Rounding can affect close choices,
    /// regret matching and stopping rounds. Only the supplied finite game is priced.
    ///
    /// The same work and memory caps include group sorting and indexes.
    /// The original plan must still fit. A sort may finish before cancellation.
    pub fn solve_grouped(
        &self,
        options: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Grouped<Report>>, String> {
        let mut groups = Groups::default();
        let result = self.chips(options, Some(&mut groups), cancel)?;
        Ok(result.map(|report| Grouped {
            stats: groups.stats,
            report,
        }))
    }

    fn chips(
        &self,
        options: Options,
        mut groups: Option<&mut Groups>,
        cancel: &AtomicBool,
    ) -> Result<Option<Report>, String> {
        let limits = Limits {
            threads: options.threads,
            max_iterations: options.max_iterations,
            target: options.target_ticks,
            max_memory_mb: options.max_memory_mb,
        };
        let Some(schedule) = self.prepare(limits, 0, 0, groups.as_deref_mut(), cancel)? else {
            return Ok(None);
        };
        schedule.train(Payoffs::cash(self, groups.as_deref()), limits, cancel)
    }

    fn prepare(
        &self,
        options: Limits,
        extra_work: u128,
        extra_bytes: u128,
        groups: Option<&mut Groups>,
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
        let t = options.max_iterations as u128;
        let sweeps = if self.stats.rows == 0 {
            1
        } else if options.target.is_some() {
            t + t.div_ceil(32)
        } else {
            t + 1
        };
        self.schedule(
            Budget {
                threads: options.threads,
                max_memory_mb: options.max_memory_mb,
                sweeps,
            },
            extra_work,
            extra_bytes,
            groups,
            cancel,
        )
    }

    fn schedule(
        &self,
        budget: Budget,
        mut extra_work: u128,
        mut extra_bytes: u128,
        mut groups: Option<&mut Groups>,
        cancel: &AtomicBool,
    ) -> Result<Option<Schedule>, String> {
        // Tree <= 2^18 nodes, <= 2^20 worlds, <= 9 seats and <= 7 actions.
        // Keep products wide until the budget guarantees they fit usize.
        let seats = self.tree.root().committed().len();
        let workers = budget.threads.min(seats);
        let nodes = self.nodes.len() as u128;
        let check = |work: u128, bytes: u128| {
            if work > MAX_WORK {
                return Err(format!(
                    "{work} work units exceed {MAX_WORK}. Reduce the tree, scenarios or requested sweeps."
                ));
            }

            if bytes > (budget.max_memory_mb as u128) << 20 {
                return Err(format!(
                    "The workspace needs at least {bytes} bytes. Reduce the tree or scenarios, or increase the memory budget."
                ));
            }
            Ok(())
        };
        let mut worlds = self.scenarios.len() as u128;
        if let Some(g) = groups.as_deref_mut() {
            let budget = |w, b| check(extra_work + w, extra_bytes + b);
            if g.build(self, budget, cancel)?.is_none() {
                return Ok(None);
            }
            worlds = g.stats.groups as u128;
            extra_work += g.stats.work_units;
            extra_bytes += g.stats.solve_bytes as u128;
        }
        let work = extra_work
            + (nodes * worlds * seats as u128 + self.stats.cells as u128) * budget.sweeps;
        let steps = 2 * nodes - 1;
        let fixed = extra_bytes
            + steps * size_of::<Step>() as u128
            + self.stats.cells as u128 * (size_of::<Cell>() + 2 * size_of::<f64>()) as u128
            + self.stats.rows as u128 * 2 * size_of::<Metric>() as u128
            + (workers * (STACK + size_of::<Vec<Flow>>())
                + seats * (size_of::<Job>() + size_of::<Seat>())
                + size_of::<Schedule>()
                + size_of::<Report>()) as u128;
        check(work, fixed)?;
        let mut schedule = Schedule {
            steps: Vec::with_capacity(steps as usize),
            ..Schedule::default()
        };
        if schedule.add(self, self.tree.root(), 0, cancel).is_none() {
            return Ok(None);
        }
        let scratch = worlds * schedule.slots as u128;
        let bytes = fixed + scratch * workers as u128 * size_of::<Flow>() as u128;
        check(work, bytes)?;
        if let Some(g) = groups {
            g.stats.work_units = work;
            g.stats.solve_bytes = bytes as usize;
        }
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
        self.with_jobs(&payoffs, options.threads, |jobs, buffers| {
            self.run(&payoffs, options, jobs, buffers, cancel)
        })
    }

    fn with_jobs<T: Send>(
        &self,
        payoffs: &Payoffs,
        threads: usize,
        run: impl FnOnce(Vec<Job>, Vec<Vec<Flow>>) -> Option<T> + Send,
    ) -> Result<Option<T>, String> {
        let seats = payoffs.plan.tree.stacks.len();
        let workers = threads.min(seats);
        let scratch = payoffs.worlds() * self.slots;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(pool.install(|| {
            let jobs: Vec<_> = (0..seats)
                .map(|seat| Job {
                    seat,
                    cells: vec![Cell::default(); self.cells[seat]],
                    rows: vec![Metric::default(); self.rows[seat]],
                    value: Seat::default(),
                })
                .collect();
            run(jobs, vec![vec![Flow::default(); scratch]; workers])
        }))
    }

    fn run(
        &self,
        payoffs: &Payoffs,
        options: Limits,
        mut jobs: Vec<Job>,
        mut buffers: Vec<Vec<Flow>>,
        cancel: &AtomicBool,
    ) -> Option<Report> {
        let plan = payoffs.plan;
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
            let mean_gain = mean(&jobs, payoffs.unit);
            let stopped = if iterations == 0 {
                Stop::Terminal
            } else if options.target.is_some_and(|target| mean_gain <= target) {
                Stop::Target
            } else if iterations == options.max_iterations {
                Stop::Iterations
            } else {
                continue;
            };
            let result = self.finish(payoffs, &jobs, policy, mean_gain, cancel)?;
            return Some(Report {
                iterations,
                stopped,
                mean_gain,
                seats: result.seats,
                strategy: result.strategy,
                values: result.values,
                rows: result.rows,
            });
        }
    }

    fn finish(
        &self,
        payoffs: &Payoffs,
        jobs: &[Job],
        policy: Vec<f64>,
        mean_gain: f64,
        cancel: &AtomicBool,
    ) -> Option<Evaluation> {
        let plan = payoffs.plan;
        let mut report = Evaluation {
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
        (!cancel.load(Ordering::Relaxed)).then_some(report)
    }
}

fn mean(jobs: &[Job], unit: f64) -> f64 {
    jobs.iter().map(|j| j.value.gain).sum::<f64>() / jobs.len() as f64 * unit
}
