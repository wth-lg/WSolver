use super::{Play, Scratch, Sweep};
use crate::three::physical::{Storage, terminal::Load};
use std::sync::atomic::AtomicBool;

pub(super) const STACK: usize = 2 << 20;

pub(super) fn effective(map: &super::Map, workers: usize, load: Load) -> Result<usize, String> {
    if !(1..=32).contains(&workers) {
        return Err("use 1–32 card workers".into());
    }
    if workers == 1 {
        return Ok(1);
    }
    if load.by_hand && super::river::single_board(map) {
        // A tiny rank scan costs less than distributing it. Leave enough
        // terminal work in each group to amortize the joins.
        return Ok(workers
            .min(map.stats.terminals / 2)
            .min((load.visits / 8_000) as usize)
            .max(1));
    }
    Ok(if map.blocks.iter().any(|b| b.copies > 1) {
        workers
    } else if load.by_hand && map.stats.runouts > 0 {
        // A forced board can be the only source of parallel work.
        workers.min((load.visits / 8_000) as usize).max(1)
    } else {
        1
    })
}

impl<'a, B: Storage> Sweep<'a, B> {
    pub(in crate::three::physical) fn with_workers(
        game: &'a super::Game<B>,
        cancel: &'a AtomicBool,
        workers: usize,
    ) -> Result<Self, String> {
        Ok(Self {
            workers: effective(&game.map, workers, game.table.work(game.stats()))?,
            ..Self::new(game, cancel)
        })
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
        tmp: Scratch<'_>,
    ) -> Result<(), String> {
        let b = self.game.map.blocks[i];
        let (results, scratch) = tmp.values.split_at_mut(b.copies * out.len());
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
        batch.run(
            rows,
            first,
            self.workers,
            results,
            Scratch {
                values: scratch,
                scans: tmp.scans,
            },
        )?;
        for child in results.chunks_exact(out.len()) {
            super::add(out, child);
        }
        Ok(())
    }
}

struct Batch<'a, 'g, B> {
    serial: Sweep<'g, B>,
    i: usize,
    reach: [&'a [f64]; 3],
    stride: usize,
}

impl<B: Storage> Batch<'_, '_, B> {
    fn run<P: Play>(
        &self,
        mut rows: P,
        first: usize,
        workers: usize,
        results: &mut [f64],
        scratch: Scratch<'_>,
    ) -> Result<(), String> {
        let b = self.serial.game.map.blocks[self.i];
        if workers == 1 {
            for (j, out) in results.chunks_exact_mut(self.stride).enumerate() {
                let board = self.serial.game.cards().board(b.len, first + j).unwrap();
                let (sub, rest) = rows.split(b.span);
                rows = rest;
                self.serial.play(
                    self.i,
                    board,
                    self.reach,
                    sub,
                    out,
                    Scratch {
                        values: scratch.values,
                        scans: scratch.scans,
                    },
                )?;
            }
            return Ok(());
        }
        // Every chance block has at least 48 cards. The two sides own
        // disjoint strategy, return-value and work slices.
        let left = workers / 2;
        let cards = (results.len() / self.stride) * left / workers;
        let (a, b) = rows.split(cards * b.span);
        let (x, y) = results.split_at_mut(cards * self.stride);
        let (p, q) = scratch
            .values
            .split_at_mut((scratch.values.len() / workers) * left);
        let (low_scans, high_scans) = scratch
            .scans
            .split_at_mut((scratch.scans.len() / workers) * left);
        let (low, high) = rayon::join(
            || {
                self.run(
                    a,
                    first,
                    left,
                    x,
                    Scratch {
                        values: p,
                        scans: low_scans,
                    },
                )
            },
            || {
                self.run(
                    b,
                    first + cards,
                    workers - left,
                    y,
                    Scratch {
                        values: q,
                        scans: high_scans,
                    },
                )
            },
        );
        low.and(high)
    }
}
