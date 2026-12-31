//! Exhaustive one-round diagnostics when no other player was dealt
//! in. The two unknown board cards on a flop can be unordered because
//! there is no later betting decision in the evaluated game.

use super::{COMBOS, Item, Policy};
use crate::table::{
    MAX_SEATS,
    external::{
        Rule,
        board::{Config, Draw, plan::STACK, policy::zeros},
    },
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, PartialEq)]
pub struct Duel {
    /// Public runouts before removing the private hands.
    pub runouts: usize,
    /// Whole-hand net ticks under the reported average policy.
    pub net: [f64; 2],
    /// Increase in expected ticks for a best response by each seat.
    pub gain: [f64; 2],
}

impl Duel {
    /// Half the sum of both unilateral gains in this restricted
    /// zero-sum game, conditional on its fixed earlier ranges.
    pub fn gap(&self) -> f64 {
        (self.gain[0] + self.gain[1]) * 0.5
    }
}

impl Policy {
    /// Enumerate all remaining chance outcomes. Only applies when
    /// two seats started the hand. The memory limit includes this
    /// policy and the temporary diagnostic arrays.
    pub fn heads_up(
        &self,
        threads: usize,
        max_memory_mb: usize,
        stop: &AtomicBool,
    ) -> Result<Option<Duel>, String> {
        if self.board.line.weights.len() != 2 {
            return Err(
                "Exact heads-up evaluation needs exactly two starting seats, including any folds."
                    .into(),
            );
        }
        let plan = self.board.plan(Config {
            batches: 1,
            draws: threads,
            threads,
            rule: Rule::Classic.into(),
            max_memory_mb,
        })?;
        let cancelled = || stop.load(Ordering::Relaxed);
        if cancelled() {
            return Ok(None);
        }
        let known = &self.board.cards;
        let mut board = [0; 5];
        board[..known.len()].copy_from_slice(known);
        let mut runouts = Vec::new();
        match known.len() {
            3 => {
                for a in 0..52 {
                    if known.contains(&a) {
                        continue;
                    }
                    for b in 0..a {
                        if known.contains(&b) {
                            continue;
                        }
                        board[3] = a;
                        board[4] = b;
                        runouts.push(board);
                    }
                }
            }
            4 => {
                for r in 0..52 {
                    if !known.contains(&r) {
                        board[4] = r;
                        runouts.push(board);
                    }
                }
            }
            _ => runouts.push(board),
        }
        let workers = plan.workers.min(runouts.len());
        let len = self.board.scratch_len();
        let mut lanes = (0..workers)
            .map(|_| Item::new(self.data.len(), len))
            .collect::<Result<Vec<_>, _>>()?;
        let mut delta = zeros(self.data.len())?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut mass = 0.;
        let mut net = 0.;
        for chunk in runouts.chunks(workers) {
            if cancelled() {
                return Ok(None);
            }
            let wave = &mut lanes[..chunk.len()];
            pool.install(|| {
                wave.par_iter_mut().zip(chunk).for_each(|(lane, &cards)| {
                    lane.evaluate(
                        self,
                        &Draw {
                            pair: [0, 1],
                            cards,
                            hands: [[0; 2]; MAX_SEATS],
                            seats: 2,
                            weight: 1.,
                        },
                        true,
                    );
                })
            });
            for lane in wave {
                mass += lane.mass;
                net += lane.net;
                for (d, &x) in delta.iter_mut().zip(&lane.delta) {
                    *d += x;
                }
            }
        }
        if cancelled() {
            return Ok(None);
        }
        if !mass.is_normal() {
            return Err("This board has no compatible hands.".into());
        }
        let mut choices = vec![0; self.board.tree.node_count() * COMBOS];
        let gains = self.responses(&mut delta, &mut choices, true);
        let gain = [gains[0] / mass, gains[1] / mass];
        Ok(Some(Duel {
            runouts: runouts.len(),
            net: [net / mass, -net / mass],
            gain,
        }))
    }
}
