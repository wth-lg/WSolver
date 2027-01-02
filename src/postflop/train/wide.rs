use super::{Clock, CompactEstimate, Mode, Preflight, Progress, Trainer, update::Schedule};
use crate::navigation::{Solved, Tree};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

const MIB: usize = 1 << 20;

/// A single physical f32 Stock flop with reports. Planning reserves no workers
/// or learned arrays. Only [Self::run] can spend a separate memory allowance.
pub struct WideStockPlan {
    tree: Tree,
    prepared: Preflight,
    quote: CompactEstimate,
}

impl Tree {
    /// Quote this exact street for [WideStockPlan::run]. Use an ordinary
    /// validated spot with up to 16 workers, up to 240 seconds and no locks.
    /// The run gets its own clock, so waiting for approval costs no solve time.
    pub fn plan_wide_stock(self, cancel: &AtomicBool) -> Result<WideStockPlan, String> {
        let spot = self.spot();
        if spot.flop.is_none() || !spot.locks.is_empty() {
            return Err("wide Stock requires a flop without locks".into());
        }
        if spot.threads > 16 || spot.max_seconds.is_some_and(|s| s > 240.) {
            return Err("wide Stock supports at most 16 threads and 240 seconds".into());
        }
        let prepared = Preflight::new(spot.clone(), Mode::Physical, cancel)?;
        let quote = prepared.estimate(Schedule::Stock)?;
        let plan = WideStockPlan {
            tree: self,
            prepared,
            quote,
        };
        let max = WideStockPlan::MAX_MIB;
        if plan.minimum_mib() > max {
            return Err(format!(
                "wide Stock with reports needs {} MiB, above the {max} MiB limit",
                plan.minimum_mib()
            ));
        }
        Ok(plan)
    }
}

impl WideStockPlan {
    /// Ceiling for one explicit allowance including reports. The spot keeps its own limit.
    pub const MAX_MIB: usize = crate::MAX_SOLVE_MIB;

    /// Original input and legal actions, including the reusable spot budget.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// Use `with_reports_bytes` for this run. Fit flags here and on the
    /// returned solution compare against the original spot budget.
    pub fn estimate(&self) -> &CompactEstimate {
        &self.quote
    }

    pub fn minimum_mib(&self) -> usize {
        self.quote.with_reports_bytes.div_ceil(MIB)
    }

    pub fn deadline_seconds(&self) -> f64 {
        self.tree.spot().max_seconds.unwrap_or(60.)
    }

    /// Run off the UI thread with an explicit logical budget up to [Self::MAX_MIB].
    /// Only one wide run can be active in this process. Uses the complete
    /// checkpoints and cancellation rules of [Tree::solve_compact_guarded].
    /// The allowance expires here. Results above the original spot budget
    /// cannot be saved as Compact snapshots.
    pub fn run(
        self,
        limit_mib: usize,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Solved, String> {
        let clock = Clock {
            start: Instant::now(),
            limit: self.deadline_seconds(),
        };
        clock.check(cancel)?;
        // A training-only fit can still be short of the two report buffers.
        let size = self.prepared.sizing(self.quote.threads);
        let layout = &self.prepared.layout;
        let bytes = layout.with_reports(size.estimated_bytes, layout.report_bytes());
        if bytes != self.quote.with_reports_bytes {
            return Err("wide Stock report estimate changed".into());
        }
        let max = Self::MAX_MIB;
        if !(self.minimum_mib()..=max).contains(&limit_mib) {
            return Err(format!(
                "wide Stock with reports needs a limit of {} to {max} MiB",
                self.minimum_mib()
            ));
        }
        let limit = limit_mib
            .checked_mul(MIB)
            .ok_or("wide Stock limit overflow")?;
        let grant = Grant::reserve(limit)?;
        let trainer =
            Trainer::allocate_inner(self.prepared, clock, size, Vec::new(), Some(&grant), cancel)?;
        self.tree.run_compact(
            trainer,
            Schedule::Stock.into(),
            Mode::Physical,
            cancel,
            notify,
            true,
        )
    }
}

static BUSY: AtomicBool = AtomicBool::new(false);

pub(super) struct Grant(usize);
impl Grant {
    fn reserve(bytes: usize) -> Result<Self, String> {
        if BUSY.swap(true, Ordering::Acquire) {
            return Err("another wide Stock solve is active".into());
        }
        Ok(Self(bytes))
    }

    pub(super) fn bytes(&self) -> usize {
        self.0
    }
}

impl Drop for Grant {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

pub(super) fn plane(cells: usize, clock: &Clock, cancel: &AtomicBool) -> Result<Vec<f32>, String> {
    clock.check(cancel)?;
    let mut values = Vec::new();
    values
        .try_reserve_exact(cells)
        .map_err(|_| "could not reserve memory for wide Stock training")?;
    while values.len() < cells {
        clock.check(cancel)?;
        let chunk = (cells - values.len()).min(MIB / size_of::<f32>());
        values.resize(values.len() + chunk, 0.);
    }
    Ok(values)
}
