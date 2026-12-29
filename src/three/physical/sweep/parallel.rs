use super::{Play, Sweep};
use std::sync::atomic::AtomicBool;

const STACK: usize = 2 << 20;

impl<'a> Sweep<'a> {
    pub(in crate::three::physical) fn with_workers(
        game: &'a super::Game,
        cancel: &'a AtomicBool,
        workers: usize,
    ) -> Result<Self, String> {
        if !(1..=32).contains(&workers) {
            return Err("use 1–32 card workers".into());
        }
        let mut sweep = Self::new(game, cancel);
        if workers > 1 && game.map.blocks.iter().any(|b| b.copies > 1) {
            sweep.workers = workers;
        }
        Ok(sweep)
    }

    pub(in crate::three::physical) fn stack_bytes(&self) -> usize {
        if self.workers > 1 {
            self.workers * STACK
        } else {
            0
        }
    }

    pub(in crate::three::physical) fn install<T: Send>(
        &self,
        job: impl FnOnce() -> Result<T, String> + Send,
    ) -> Result<T, String> {
        if self.workers == 1 {
            return job();
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(self.workers)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        pool.install(job)
    }

    pub(super) fn chance<P: Play>(
        &self,
        i: usize,
        first: usize,
        reach: [&[f64]; 3],
        rows: P,
        out: &mut [f64],
        tmp: &mut [f64],
    ) -> Result<(), String> {
        let b = self.game.map.blocks[i];
        let (results, scratch) = tmp.split_at_mut(b.copies * out.len());
        // Only split on the first chance node. Flop workers can reuse
        // their whole scratch for each turn and its serial river traversal.
        let batch = Batch {
            serial: Sweep {
                workers: 1,
                ..*self
            },
            i,
            reach,
            stride: out.len(),
        };
        batch.run(rows, first, self.workers, results, scratch)?;
        for child in results.chunks_exact(out.len()) {
            super::add(out, child);
        }
        Ok(())
    }
}

struct Batch<'a, 'g> {
    serial: Sweep<'g>,
    i: usize,
    reach: [&'a [f64]; 3],
    stride: usize,
}

impl Batch<'_, '_> {
    fn run<P: Play>(
        &self,
        mut rows: P,
        first: usize,
        workers: usize,
        results: &mut [f64],
        scratch: &mut [f64],
    ) -> Result<(), String> {
        let b = self.serial.game.map.blocks[self.i];
        if workers == 1 {
            for (j, out) in results.chunks_exact_mut(self.stride).enumerate() {
                let board = self.serial.game.cards().board(b.len, first + j).unwrap();
                let (sub, rest) = rows.split(b.span);
                rows = rest;
                self.serial
                    .play(self.i, board, self.reach, sub, out, scratch)?;
            }
            return Ok(());
        }
        // Every chance block has at least 48 cards. The two sides own
        // disjoint strategy, return-value and work slices.
        let left = workers / 2;
        let cards = (results.len() / self.stride) * left / workers;
        let (a, b) = rows.split(cards * b.span);
        let (x, y) = results.split_at_mut(cards * self.stride);
        let (p, q) = scratch.split_at_mut((scratch.len() / workers) * left);
        let (low, high) = rayon::join(
            || self.run(a, first, left, x, p),
            || self.run(b, first + cards, workers - left, y, q),
        );
        low.and(high)
    }
}
