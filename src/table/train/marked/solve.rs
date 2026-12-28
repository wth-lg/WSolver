use super::{AtomicBool, Evaluation, MAX_SIZES, Plan, Relaxed, Row};
use crate::table::train::plan::STACK;

/// A single averaged policy and its exact legal responses in the marked game.
#[derive(Debug, PartialEq)]
pub struct Report {
    /// Completed simultaneous sweeps. Zero when the blinds closed betting.
    pub iterations: u32,
    pub average: Evaluation,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    regret: f64,
    sum: f64,
}

type History = [Cell; MAX_SIZES + 3];

pub(super) struct Round {
    history: Vec<History>,
    positive: f64,
    average: f64,
}

impl Round {
    pub(super) fn update(
        &mut self,
        i: usize,
        own: f64,
        policy: &[f64],
        ev: f64,
        values: impl Iterator<Item = f64>,
    ) {
        for ((cell, &p), q) in self.history[i].iter_mut().zip(policy).zip(values) {
            let keep = if cell.regret > 0. { self.positive } else { 0.5 };
            cell.regret = cell.regret * keep + (q - ev);
            cell.sum = cell.sum * self.average + own * p;
        }
    }

    fn freeze(&self, rows: &mut [Row], final_round: bool) {
        for (row, history) in rows.iter_mut().zip(&self.history) {
            let policy = &mut row.strategy;
            for (p, cell) in policy.iter_mut().zip(history) {
                *p = if final_round {
                    cell.sum
                } else {
                    cell.regret.max(0.)
                };
            }
            let total: f64 = policy.iter().sum();
            if total > 0. {
                for p in policy {
                    *p /= total;
                }
            } else {
                let uniform = 1. / policy.len() as f64;
                policy.fill(uniform);
            }
        }
    }
}

impl Plan<'_> {
    /// Train for 1–100,000 rounds of simultaneous discounted CFR on this
    /// plan's cached deals, then measure both responses to the average.
    /// Uses the [Table schedule](crate::table::train) serially. A small
    /// mean gain can coexist with large conditional losses on rare flops.
    ///
    /// Allow 1–256 MiB for training and the report beyond the borrowed plan,
    /// excluding allocator and runtime overhead. At most 500 million seat ×
    /// node × pair × (marks + 1) visits including the final measurement.
    /// Leave cancellation set to return Ok(None) without a partial report.
    pub fn solve(
        &self,
        iterations: u32,
        max_memory_mb: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Report>, String> {
        if cancel.load(Relaxed) {
            return Ok(None);
        }
        if !(1..=100_000).contains(&iterations) || !(1..=256).contains(&max_memory_mb) {
            return Err("Use 1–100000 iterations and 1–256 MiB for training.".into());
        }
        let rows: usize = self.decisions().map(|(_, keys)| keys.len()).sum();
        let iterations = if rows == 0 { 0 } else { iterations };
        // At most 128 nodes, 64 deals and eight marks. Charge each marked
        // branch even when blocked, and one more for the forced checkdown.
        let work = 2
            * (u64::from(iterations) + 1)
            * self.tree.node_count() as u64
            * self.deals.len() as u64
            * (self.deals[0].marked.len() as u64 + 1);
        if work > 500_000_000 {
            return Err(format!(
                "{work} visits exceed 500000000. Reduce iterations, hands or marks."
            ));
        }
        let bytes = STACK
            + rows
                * (size_of::<History>()
                    + size_of::<Row>()
                    + 2 * (MAX_SIZES + 3) * size_of::<f64>());
        if bytes > max_memory_mb << 20 {
            return Err(format!(
                "Training needs {bytes} bytes. Increase the training budget."
            ));
        }

        let Some(mut rows) = self.freeze(cancel, |node, _| {
            let p = 1. / node.choices().len() as f64;
            node.choices().map(move |(a, _)| (a, p))
        })?
        else {
            return Ok(None);
        };
        let mut round = Round {
            history: vec![History::default(); rows.len()],
            positive: 0.,
            average: 0.,
        };
        for t in 1..=iterations {
            let time = f64::from(t);
            round.positive = 1. / (1. + time.powf(-1.5));
            round.average = (time / (time + 1.)).powi(3);
            for seat in 0..2 {
                let result = self.sweep(seat, &mut rows, Some(&mut round), cancel);
                if cancel.load(Relaxed) {
                    return Ok(None);
                }
                result?;
            }
            // Neither seat sees the other's update until the next round.
            round.freeze(&mut rows, t == iterations);
        }
        Ok(self.certify(rows, cancel)?.map(|average| Report {
            iterations,
            average,
        }))
    }
}
