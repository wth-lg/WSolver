//! Serial heads-up training on one fixed river. [`Trainer`] reuses its
//! tree and buffers across independent runs. The default [crate::solve] is unchanged.
//! Both best responses face the same average profile. Without rake, exploitability is half
//! the sum of their gains, expressed as a percentage of the starting pot.

mod rake;
pub use rake::{Rake, RakedOutcome, RakedProgress};

#[cfg(test)]
mod tests;
mod train;

use crate::{
    Solution, Spot, Stop,
    equity::river::{Mass, Plan},
    navigation::Tree,
};
use chop_solver::{
    cards::card_name,
    cells::Storage,
    range::Combo,
    solve::{ComboReport, NodeReport, RootValue},
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use train::{Pass, State};

#[derive(Clone, Copy, Debug)]
pub enum Schedule {
    /// DCFR with fixed exponents (1.5, 0, 3).
    Stock,
    /// Zhang et al., [HS-DCFR(15), Eq. 4](https://arxiv.org/html/2404.09097).
    /// The planned horizon is the spot's iteration cap, even on an early stop.
    Hs15,
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub iterations: u32,
    pub seconds: f64,
    /// Average-profile chip EV, OOP then IP.
    pub ev: [f64; 2],
    pub best_response_ev: [f64; 2],
    /// Improvement in chips for each player deviating alone.
    pub gain: [f64; 2],
    pub exploitability_pct: f64,
}

#[derive(Debug)]
pub enum Outcome {
    Finished {
        solution: Solution,
        progress: Progress,
        /// Conditional best-response gains in chips, aligned with optional
        /// solution.root_values. Blocked combos have no value.
        root_gains: Option<[Vec<Option<f64>>; 2]>,
    },
    /// Final measurement without constructing the node reports.
    Cancelled(Progress),
}

// A power-of-two unit keeps even the smallest f32 input weight normal
// when split across actions. Ratios cancel the scale, and products use f64.
const REACH_UNIT: f32 = f32::MIN_POSITIVE;

pub struct Trainer {
    tree: Tree,
    plan: Plan,
    states: Vec<State>,
    scratch: Vec<f64>,
    mass: Vec<Mass>,
    gain: [Vec<f64>; 2],
    deals: f64,
}

impl Trainer {
    /// Requires a street start with native floating-point storage and no locks.
    /// The thread count is an upper bound. There are no chance nodes to merge.
    /// The memory cap covers plan, array and report payloads, excluding the
    /// navigation tree, input, allocator overhead and stack.
    pub fn new(spot: Spot) -> Result<Self, String> {
        if spot.flop.is_some()
            || spot.turn.is_some()
            || !spot.after.is_empty()
            || !spot.locks.is_empty()
            || spot.storage != Storage::F32
        {
            return Err(
                "expected a river start with no locks, earlier menus, after line or i16 storage"
                    .into(),
            );
        }
        if !(1..=64).contains(&spot.threads) || spot.max_seconds.is_some_and(|t| t > 3600.) {
            return Err("expected 1 to 64 threads and at most 3600 seconds".into());
        }
        let plan = Plan::new(&spot.board, [&spot.oop_range, &spot.ip_range])?;
        let tree = Tree::new(spot)?;
        let sizes = plan.combos().map(<[Combo]>::len);
        let width = sizes[0].max(sizes[1]);
        let total = sizes.iter().sum::<usize>();
        let mut bytes = plan.heap_bytes()
            + width * (size_of::<Mass>() + size_of::<f64>())
            + total * (size_of::<RootValue>() + 4 + size_of::<f64>() + size_of::<Option<f64>>());
        for d in tree.decisions() {
            let rows = sizes[d.player];
            let cells = rows * d.choices.len();
            bytes += size_of::<State>()
                + size_of::<NodeReport>()
                + total * (size_of::<f32>() + size_of::<f64>())
                + cells * (4 * size_of::<f64>() + 2 * size_of::<f32>() + size_of::<Option<f32>>())
                + rows * (size_of::<ComboReport>() + 4)
                + d.choices.len() * size_of::<crate::navigation::Action>()
                + d.line
                    .iter()
                    .map(|key| size_of::<String>() + key.len())
                    .sum::<usize>();
        }
        if bytes > tree.spot().max_memory_mb * 1024 * 1024 {
            return Err(format!(
                "river arrays and reports need {bytes} bytes, above max_memory_mb"
            ));
        }
        let mut states: Vec<_> = tree
            .decisions()
            .iter()
            .map(|d| State::new(sizes, d))
            .collect();
        for (dst, hands) in states[0].reach.iter_mut().zip(plan.combos()) {
            for (w, h) in dst.iter_mut().zip(hands) {
                *w = h.weight / REACH_UNIT;
            }
        }
        let mut mass = vec![Mass::default(); width];
        plan.masses(0, &states[0].reach[1], &mut mass[..sizes[0]])?;
        let deals = states[0].reach[0]
            .iter()
            .zip(&mass)
            .map(|(&w, m)| f64::from(w) * live(m))
            .sum::<f64>();
        if !deals.is_finite() || deals <= 0. {
            return Err("expected positive live deal weight".into());
        }
        Ok(Self {
            tree,
            plan,
            states,
            scratch: vec![0.; width],
            mass,
            gain: sizes.map(|n| vec![0.; n]),
            deals,
        })
    }

    /// Node indices and action columns in every completed solution match this tree.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// Start from uniform play. Poll cancellation and the time budget (default
    /// 60 seconds) between complete OOP/IP rounds. Measure every 32 rounds and
    /// at the stop. The last measurement and reports can run past the budget.
    pub fn run(
        &mut self,
        schedule: Schedule,
        cancel: &AtomicBool,
        mut notify: impl FnMut(Progress),
    ) -> Result<Outcome, String> {
        let result = self.run_raked(Rake::default(), schedule, cancel, |p| notify(p.no_rake()))?;
        Ok(match result {
            RakedOutcome::Cancelled(p) => Outcome::Cancelled(p.no_rake()),
            RakedOutcome::Finished {
                progress,
                stopped,
                seconds,
                tree_nodes,
                nodes,
                root_values,
                root_gains,
            } => Outcome::Finished {
                solution: Solution {
                    stopped,
                    iterations: progress.iterations,
                    exploitability_pct: progress.mean_gain_pct,
                    seconds,
                    tree_nodes,
                    nodes,
                    root_values,
                },
                progress: progress.no_rake(),
                root_gains,
            },
        })
    }

    /// Start a fresh cash river run with the same budgets and callbacks as [Self::run].
    /// The spot's `target_exploitability` sets the threshold for [RakedProgress::mean_gain_pct].
    /// With variable rake the game is general-sum. This measures unilateral
    /// deviations from the observed profile, with no guarantee of convergence.
    pub fn run_raked(
        &mut self,
        rake: Rake,
        schedule: Schedule,
        cancel: &AtomicBool,
        mut notify: impl FnMut(RakedProgress),
    ) -> Result<RakedOutcome, String> {
        let start = Instant::now();
        let limit = self.tree.spot().max_seconds.unwrap_or(60.);
        let cap = self.tree.spot().max_iterations;
        let target = f64::from(self.tree.spot().target_exploitability);
        for state in &mut self.states {
            state.regret.fill(0.);
            state.sum.fill(0.);
        }
        let mut iterations = 0;
        self.forward(0, false);
        loop {
            if !cancel.load(Ordering::Relaxed) && start.elapsed().as_secs_f64() < limit {
                iterations += 1;
                let pass = Pass::training(schedule, iterations, cap);
                for hero in 0..2 {
                    // Only the opponent has updated since this seat last played.
                    self.forward(1 - hero, false);
                    self.backward(hero, pass, rake)?;
                }
            }
            if !iterations.is_multiple_of(32)
                && iterations < cap
                && !cancel.load(Ordering::Relaxed)
                && start.elapsed().as_secs_f64() < limit
            {
                continue;
            }
            let progress = self.measure(iterations, start, rake)?;
            notify(progress);
            let stopped = if cancel.load(Ordering::Relaxed) {
                return Ok(RakedOutcome::Cancelled(progress));
            } else if iterations > 0 && progress.mean_gain_pct <= target {
                Stop::Target
            } else if start.elapsed().as_secs_f64() >= limit {
                Stop::Deadline
            } else if iterations == cap {
                Stop::Iterations
            } else {
                // Measurement replaced both current policies with averages.
                self.forward(0, false);
                continue;
            };
            return self.report(progress, stopped, start);
        }
    }

    fn measure(
        &mut self,
        iterations: u32,
        start: Instant,
        rake: Rake,
    ) -> Result<RakedProgress, String> {
        self.forward(0, true);
        self.forward(1, true);
        let mut ev = [0.; 2];
        let mut best_response_ev = [0.; 2];
        let mut gain = [0.; 2];
        for hero in 0..2 {
            self.gain[hero].fill(0.);
            self.backward(hero, Pass::Best, rake)?;
            gain[hero] = self.gain[hero].iter().sum::<f64>() / self.deals;
            best_response_ev[hero] = self.root_ev(hero);
            self.backward(hero, Pass::Average, rake)?;
            ev[hero] = self.root_ev(hero);
        }
        let pot = f64::from(self.tree.spot().pot);
        let mean_gain_pct = 50. * (gain[0] + gain[1]) / pot;
        let expected_rake = self.expected_rake(rake)?;
        let balance_residual = ev[0] + ev[1] + expected_rake - pot;
        if !ev
            .into_iter()
            .chain(best_response_ev)
            .chain(gain)
            .chain([mean_gain_pct, expected_rake, balance_residual])
            .all(f64::is_finite)
        {
            return Err("non-finite river value".into());
        }
        Ok(RakedProgress {
            iterations,
            seconds: start.elapsed().as_secs_f64(),
            ev,
            best_response_ev,
            gain,
            mean_gain_pct,
            expected_rake,
            balance_residual,
        })
    }

    fn report(
        &mut self,
        p: RakedProgress,
        stopped: Stop,
        start: Instant,
    ) -> Result<RakedOutcome, String> {
        let combos = self.plan.combos();
        let mut roots = [Vec::new(), Vec::new()];
        let mut gains = [Vec::new(), Vec::new()];
        if self.tree.spot().root_values {
            for hero in 0..2 {
                let root = &self.states[0];
                self.plan.masses(
                    hero,
                    &root.reach[1 - hero],
                    &mut self.mass[..combos[hero].len()],
                )?;
                gains[hero] = self.gain[hero]
                    .iter()
                    .enumerate()
                    .map(|(i, &g)| {
                        let weight = f64::from(root.reach[hero][i]) * live(&self.mass[i]);
                        (weight > 0.).then(|| g / weight)
                    })
                    .collect();
                roots[hero] = combos[hero]
                    .iter()
                    .enumerate()
                    .map(|(i, h)| RootValue {
                        cards: name(h),
                        weight: h.weight,
                        ev: conditional(root.value[hero][i], &self.mass[i]),
                    })
                    .collect();
            }
        }
        let mut nodes = Vec::with_capacity(self.states.len());
        let mut tree_nodes = 1;
        for (d, s) in self.tree.decisions().iter().zip(&self.states) {
            let hero = d.player;
            let n = combos[hero].len();
            let opp = &s.reach[1 - hero];
            self.plan.masses(hero, opp, &mut self.mass[..n])?;
            let total = |reach: &[f32]| reach.iter().map(|&x| f64::from(x)).sum::<f64>();
            let rows = combos[hero]
                .iter()
                .enumerate()
                .map(|(i, h)| ComboReport {
                    cards: name(h),
                    weight: h.weight,
                    reach: s.reach[hero][i] * REACH_UNIT,
                    strategy: s.policy.chunks_exact(n).map(|a| a[i] as f32).collect(),
                    ev: s
                        .action
                        .chunks_exact(n)
                        .map(|a| conditional(a[i], &self.mass[i]))
                        .collect(),
                })
                .collect();
            tree_nodes += d.choices.len();
            nodes.push(NodeReport {
                line: d.line.clone(),
                player: hero,
                actions: d.choices.iter().map(|c| c.action).collect(),
                opponent_reach: (total(opp) / total(&self.states[0].reach[1 - hero])) as f32,
                combos: rows,
            });
        }
        Ok(RakedOutcome::Finished {
            stopped,
            seconds: start.elapsed().as_secs_f64(),
            tree_nodes,
            nodes,
            root_values: self.tree.spot().root_values.then_some(roots),
            progress: p,
            root_gains: self.tree.spot().root_values.then_some(gains),
        })
    }
}

fn name(hand: &Combo) -> String {
    hand.cards.map(card_name).concat()
}
fn live(m: &Mass) -> f64 {
    m.win + m.tie + m.loss
}
fn conditional(value: f64, m: &Mass) -> Option<f32> {
    let mass = live(m);
    (mass > 0.).then(|| (value / mass) as f32)
}
