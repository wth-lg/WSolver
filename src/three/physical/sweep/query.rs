//! Price a stored strategy within its own memory and thread budget.
use super::{Footprint, Profile, Storage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryCost {
    /// Maximum simultaneous traversal threads, including the caller for serial work.
    pub workers: usize,
    /// Game, policy, results, traversal buffers and any worker stacks.
    /// Excludes runtime and allocator overhead.
    pub bytes: usize,
}

impl<T: Storage> Profile<T> {
    /// Select the largest affordable pool for a full best-reply check.
    /// Both the constrained and unconstrained check have the same cost.
    pub fn evaluation_cost(&self, workers: usize, memory_mib: usize) -> Result<QueryCost, String> {
        self.query_cost(workers, memory_mib, 0, "evaluation")
    }

    pub(super) fn query_cost(
        &self,
        workers: usize,
        memory_mib: usize,
        extra: usize,
        name: &str,
    ) -> Result<QueryCost, String> {
        let g = &self.game;
        let load = g.table.work(g.stats());
        load.check()?;
        let quote = |n| -> Result<QueryCost, String> {
            let f = Footprint::new(g.cards(), &g.map, n, load)?;
            Ok(QueryCost {
                workers: f.workers,
                bytes: g.profile_bytes() + extra + f.bytes() + load.bytes(f.groups()),
            })
        };
        let limit = if (1..=crate::MAX_SOLVE_MIB).contains(&memory_mib) {
            memory_mib << 20
        } else {
            0
        };
        let max = quote(workers)?;
        if max.bytes <= limit {
            return Ok(max);
        }
        let mut best = quote(1)?;
        if best.bytes > limit {
            return Err(format!(
                "{name} needs {} MiB. Use 1–8192 MiB or a smaller tree.",
                best.bytes.div_ceil(1 << 20)
            ));
        }
        let mut high = max.workers;
        while best.workers + 1 < high {
            let n = (best.workers + high) / 2;
            let candidate = quote(n)?;
            if candidate.bytes <= limit {
                best = candidate;
            } else {
                high = n;
            }
        }
        Ok(best)
    }
}
