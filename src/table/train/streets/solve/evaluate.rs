use super::{Budget, Hand, Metric, Node, Payoffs, Plan, Seat, hand, mean};
use crate::table::{Action, train::streets::Row};
use std::sync::atomic::{AtomicBool, Ordering};

/// One fixed cash profile on the supplied joint deal distribution.
#[derive(Debug, PartialEq)]
pub struct Evaluation {
    /// Net ticks per deal from before forced posts, in table seat order.
    pub seats: Vec<Seat>,
    /// Mean unilateral improvement in ticks per deal. A multiplayer diagnostic.
    pub mean_gain: f64,
    pub(super) strategy: Vec<f64>,
    pub(super) values: Vec<f64>,
    pub(super) rows: Vec<Metric>,
}

impl Evaluation {
    /// Look up a [Row::index] from this plan, including off-policy decisions.
    pub fn row(&self, index: usize) -> Option<Hand<'_>> {
        hand(index, &self.rows, &self.strategy, &self.values)
    }
}

impl Plan<'_> {
    /// Measure a fixed cash policy and each seat's legal best response without training.
    ///
    /// Calls `policy` once per row in [Row::index] order, including unreachable
    /// lines. Supply every (action, probability) in [Node::choices] order, including
    /// zeros. Each row applies to all worlds with that same visible key. Probabilities
    /// must be in `[0, 1]` and sum to one within 1e-12. Accepted rows are
    /// renormalized before the sweep. Missing, extra or out-of-order actions
    /// reject the whole profile before any seat is evaluated.
    ///
    /// Uses one ungrouped measurement under [Self::solve]'s work and workspace
    /// limits (1–16 workers, 1–256 MiB), excluding caller-owned policy storage.
    /// Cancellation returns Ok(None), including between row callbacks.
    pub fn evaluate<'p, I>(
        &'p self,
        threads: usize,
        max_memory_mb: usize,
        cancel: &AtomicBool,
        mut policy: impl FnMut(Node<'p>, Row<'p>) -> I,
    ) -> Result<Option<Evaluation>, String>
    where
        I: IntoIterator<Item = (Action, f64)>,
    {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if !(1..=16).contains(&threads) || !(1..=256).contains(&max_memory_mb) {
            return Err("Use 1–16 workers and an evaluation budget of 1–256 MiB.".into());
        }
        let budget = Budget {
            threads,
            max_memory_mb,
            sweeps: 1,
        };
        let Some(schedule) = self.schedule(budget, 0, 0, None, cancel)? else {
            return Ok(None);
        };
        let mut strategy = vec![0.; self.stats.cells];
        for i in 0..self.tree.node_count() {
            let Some(rows) = self.rows(i) else { continue };
            let node = self.tree.node(i).unwrap();
            for row in rows {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                let target = &mut strategy[row.cells.clone()];
                write_row(target, node, row.index, policy(node, row))?;
            }
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let payoffs = Payoffs::cash(self, None);
        schedule.with_jobs(&payoffs, threads, |mut jobs, mut buffers| {
            schedule.traverse(&payoffs, &mut jobs, &strategy, &mut buffers, None, cancel)?;
            schedule.finish(&payoffs, &jobs, strategy, mean(&jobs, payoffs.unit), cancel)
        })
    }
}

fn write_row(
    target: &mut [f64],
    node: Node<'_>,
    index: usize,
    input: impl IntoIterator<Item = (Action, f64)>,
) -> Result<(), String> {
    let mut input = input.into_iter();
    let mismatch = || format!("Row {index} needs every legal action in choice order.");
    let mut total = 0.;
    for ((expected, _), slot) in node.choices().zip(target.iter_mut()) {
        let (action, p) = input.next().ok_or_else(mismatch)?;
        if action != expected {
            return Err(mismatch());
        }
        if !(0.0..=1.0).contains(&p) {
            return Err(format!("Row {index} needs finite probabilities in [0, 1]."));
        }
        *slot = p;
        total += p;
    }
    if input.next().is_some() {
        return Err(mismatch());
    }
    if (total - 1.).abs() > 1e-12 {
        return Err(format!("Row {index} probabilities must sum to one."));
    }
    for p in target {
        *p /= total;
    }
    Ok(())
}
