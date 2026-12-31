//! Public boards for practice. Condition on preflop only. A later
//! betting pattern can be replayed on the new board as an exercise.

use super::{Card, Line};
use crate::{equity::multiway::sample::Stream, table::external::Direct};

/// Prepared ranges include every player dealt in. A practice set
/// reveals no private hands from the deal used to choose its boards.
pub struct Flops {
    direct: Direct,
    seed: u64,
}

impl Line {
    pub fn flops(&self) -> Result<Flops, &'static str> {
        if !self.rounds.is_empty() {
            return Err("Start new flops from the original preflop line.");
        }
        Ok(Flops {
            direct: Direct::physical(&self.weights)?,
            seed: self.seed,
        })
    }
}

impl Flops {
    /// Five unordered flops without replacement, sampled by reach.
    /// Sets reserve adjacent, disjoint blocks above all street intervals.
    pub fn deal(&self, set: u32) -> Result<[[Card; 3]; 5], &'static str> {
        const ATTEMPTS: u64 = 1 << 16;
        const SCALE: u64 = 1 << 53;
        let base = (1u64 << 54) + u64::from(set) * 2 * ATTEMPTS;
        let mut flops = [[0; 3]; 5];
        let mut count = 0;
        for i in 0..ATTEMPTS {
            let proposal = base + 2 * i;
            let Some(draw) = self.direct.partial(self.seed, proposal, &[], 0, None)? else {
                continue;
            };
            // Each legal fraction and each raw/rounded ticket ratio
            // is at most one. Accepting by their product cancels
            // the bias from fitting the next hand around earlier ones.
            let ticket = Stream::new(self.seed, proposal + 1)
                .bounded(SCALE, 1)
                .map_err(|_| "Could not draw a practice board.")?;
            if ticket as f64 >= draw.weight * SCALE as f64 {
                continue;
            }
            let [a, b, c, ..] = draw.board;
            let mut flop = [a, b, c];
            flop.sort_unstable();
            if flops[..count].contains(&flop) {
                continue;
            }
            flops[count] = flop;
            count += 1;
            if count == flops.len() {
                return Ok(flops);
            }
        }
        Err("Too few legal deals for five flops. Try a less restricted line.")
    }
}
