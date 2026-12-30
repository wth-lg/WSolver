//! Bound the temporary storage for disjoint card queries in a private
//! thread pool. Slots stay in deck order for deterministic reductions.
use super::{QueryCost, orders::STACK};
use rayon::prelude::*;

impl QueryCost {
    pub(super) fn cards(
        fixed: usize,
        worker: usize,
        units: usize,
        workers: usize,
        memory_mib: usize,
        name: &str,
    ) -> Result<Self, String> {
        if !(1..=32).contains(&workers) {
            return Err("use 1–32 card workers".into());
        }
        if !(1..=4096).contains(&memory_mib) || fixed + worker > memory_mib << 20 {
            return Err(format!(
                "the {name} needs {} MiB. Use 1–4096 MiB or a smaller tree.",
                (fixed + worker).div_ceil(1 << 20)
            ));
        }
        let useful = (units / 8_000).max(1);
        let affordable = ((memory_mib << 20) - fixed) / (worker + STACK);
        let workers = workers.min(useful).min(affordable.max(1));
        let bytes = fixed + workers * (worker + if workers > 1 { STACK } else { 0 });
        Ok(Self { workers, bytes })
    }

    pub(super) fn fill<T: Send>(
        self,
        out: &mut [T],
        sample: impl Fn((usize, &mut T)) -> Result<(), String> + Send + Sync,
    ) -> Result<(), String> {
        if self.workers == 1 {
            return out.iter_mut().enumerate().try_for_each(sample);
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(self.workers)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        pool.install(|| out.par_iter_mut().enumerate().try_for_each(sample))
    }
}
