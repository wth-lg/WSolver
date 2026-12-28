use super::{Branch, CLASSES, Evaluation, Frame, Policy, Prepared, storage};
use crate::{
    postflop::update::{Regret, Schedule},
    table::train::Stop,
};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub schedule: Schedule,
    /// 1 through 100,000 complete alternating rounds. This fixes the horizon
    /// for both HS schedules, including when a target is reached early.
    pub max_iterations: u32,
    /// Finite, nonnegative mean gain in ticks. Check on round one, every
    /// 32 rounds and at the cap. Without a target, measure only at the cap.
    pub target_ticks: Option<f64>,
}

/// The measured average after both seats have completed the reported rounds.
pub struct Report<'a> {
    pub options: Options,
    /// Zero if the blinds closed betting.
    pub iterations: u32,
    pub stopped: Stop,
    pub policy: Policy<'a>,
    pub evaluation: Evaluation,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    regret: f64,
    sum: f64,
}

impl Branch {
    fn update(
        &self,
        frames: &mut [Frame],
        policy: &Policy<'_>,
        cells: &mut [Cell],
        hero: usize,
        (rule, average): (Regret<f64>, f64),
    ) {
        let (parent, children) = self.split(frames);
        let values = &mut parent.ev[hero];
        if self.actor != hero {
            // Opponent likelihoods were included at the leaves.
            values.fill(0.);
            for child in children {
                for (total, value) in values.iter_mut().zip(&child.ev[hero]) {
                    *total += value;
                }
            }
            return;
        }

        let rows = cells[self.cells()].chunks_exact_mut(self.width);
        for (i, (row, actions)) in self.rows(policy).zip(rows).enumerate() {
            let ev = children
                .iter()
                .zip(row)
                .map(|(child, p)| p * child.ev[hero][i])
                .sum::<f64>();
            values[i] = ev;
            for (child, cell) in children.iter().zip(actions) {
                // Counterfactual values share the same omitted deal denominator.
                // Own reach affects only averaging and already includes this action.
                let delta = child.ev[hero][i] - ev;
                cell.regret = match rule {
                    Regret::Clipped(keep) => (cell.regret * keep + delta).max(0.),
                    Regret::Signed { positive, negative } => {
                        let keep = if cell.regret > 0. { positive } else { negative };
                        cell.regret * keep + delta
                    }
                };
                cell.sum = cell.sum * average + child.reach[hero][i];
            }
        }
    }
}

impl<'a> Prepared<'a> {
    fn freeze(&self, policy: &mut Policy<'_>, cells: &[Cell], weight: impl Fn(Cell) -> f64) {
        for b in &self.branches {
            let rows = policy.probabilities[b.cells()].chunks_exact_mut(b.width);
            for (row, actions) in rows.zip(cells[b.cells()].chunks_exact(b.width)) {
                let mut total = 0.;
                for (p, &cell) in row.iter_mut().zip(actions) {
                    *p = weight(cell);
                    total += *p;
                }
                if total > 0. {
                    for p in row {
                        *p /= total;
                    }
                } else {
                    row.fill(1. / b.width as f64);
                }
            }
        }
    }

    /// Train from zero regrets, updating seat 0 then seat 1 against the
    /// updated seat 0, regardless of button. Each seat averages the policy
    /// it played on its own pass weighted by its own action reach. Matching
    /// and averaging fall back to uniform play on zero mass.
    ///
    /// Cancellation returns `Ok(None)` and leaves the workspace reusable.
    /// Each call starts a fresh solve.
    pub fn train(
        &mut self,
        options: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Report<'a>>, &'static str> {
        if !(1..=100_000).contains(&options.max_iterations)
            || options
                .target_ticks
                .is_some_and(|x| !x.is_finite() || x < 0.)
        {
            return Err("use 1–100000 rounds and a finite nonnegative target in ticks");
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }

        let count = (self.tree.node_count() - 1) * CLASSES;
        let mut cells = storage(count)?;
        cells.resize(count, Cell::default());
        let mut policy = Policy {
            tree: self.tree,
            probabilities: storage(count)?,
        };
        policy.probabilities.resize(count, 0.);

        let mut iterations = 0;
        loop {
            if !self.branches.is_empty() {
                iterations += 1;
                let coefficients = options
                    .schedule
                    .coefficients(iterations, options.max_iterations)?;
                for hero in 0..2 {
                    self.freeze(&mut policy, &cells, |c| c.regret.max(0.));
                    if self.propagate(&policy, Some(hero), cancel).is_none() {
                        return Ok(None);
                    }
                    for b in self.branches.iter().rev() {
                        if cancel.load(Ordering::Relaxed) {
                            return Ok(None);
                        }
                        b.update(&mut self.frames, &policy, &mut cells, hero, coefficients);
                    }
                }
                let check = options.target_ticks.is_some()
                    && (iterations == 1 || iterations.is_multiple_of(32));
                if !check && iterations < options.max_iterations {
                    continue;
                }
            }
            self.freeze(&mut policy, &cells, |c| c.sum);
            let Some(evaluation) = self.measure(&policy, cancel) else {
                return Ok(None);
            };
            let stopped = if iterations == 0 {
                Stop::Terminal
            } else if options
                .target_ticks
                .is_some_and(|t| evaluation.mean_gain <= t)
            {
                Stop::Target
            } else if iterations == options.max_iterations {
                Stop::Iterations
            } else {
                continue;
            };
            return Ok(Some(Report {
                options,
                iterations,
                stopped,
                policy,
                evaluation,
            }));
        }
    }
}
