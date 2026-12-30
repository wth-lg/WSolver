//! Keep just one river's worth of intermediate hands. An all-in on
//! the flop can visit 1,176 boards without a board-sized strategy.
use super::{Board, Scratch, Storage, Sweep, add};
use crate::three::physical::{check, layout::Map, runouts::Forced};
use rayon::prelude::*;

pub(super) const BATCH: usize = 48;

pub(super) fn contested(map: &Map, i: usize) -> bool {
    let b = map.blocks[i];
    b.actor.is_none() && b.len < 5 && map.tree.node(i).unwrap().live_mask().count_ones() > 1
}

impl<T: Storage> Sweep<'_, T> {
    pub(super) fn forced(
        &self,
        end: usize,
        board: Board,
        reach: [&[f64]; 3],
        out: &mut [f64],
        tmp: Scratch<'_>,
    ) -> Result<(), String> {
        let forced = Forced::new(board);
        let cards = self.game.cards();
        out.fill(0.);
        for start in (0..forced.count()).step_by(BATCH) {
            check(self.cancel)?;
            let count = BATCH.min(forced.count() - start);
            let batch = &mut tmp.values[..count * self.total];
            let width = count.div_ceil(tmp.scans.len());
            batch
                .par_chunks_mut(width * self.total)
                .zip(tmp.scans.par_iter_mut())
                .enumerate()
                .try_for_each(|(part, (values, scan))| -> Result<(), String> {
                    for (j, target) in values.chunks_exact_mut(self.total).enumerate() {
                        check(self.cancel)?;
                        let b = forced.board(cards, start + part * width + j);
                        let (one, rest) = target.split_at_mut(self.hands[0]);
                        let (two, three) = rest.split_at_mut(self.hands[1]);
                        self.game.table.leaf(
                            end,
                            b,
                            reach,
                            [one, two, three],
                            Some(scan),
                            self.cancel,
                        )?;
                    }
                    Ok(())
                })?;
            // Every final board contributes at most once per private hand.
            // Match the serial order even when a worker finishes late.
            for values in batch.chunks_exact(self.total) {
                add(out, values);
            }
        }
        for v in out {
            *v /= forced.legal();
        }
        Ok(())
    }
}
