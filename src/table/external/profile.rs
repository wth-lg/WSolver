//! External-sampling CFR on unrestricted private deals. One frozen
//! profile per batch, with counterfactual changes for every player.
//! No postflop bets, rake, or claim of multi-player convergence.
mod book;
mod draw;
pub use draw::{Deals, Draws};
mod reach;
pub use reach::{Reach, Step};
mod plan;
use super::{History, Position, Trace, Visit, trace::ACTIONS};
pub use crate::table::late::Rule;
use crate::table::{
    Action, Game,
    deals::sample::{Sample, Sampler},
    heads_up::CLASSES,
};
use book::Book;
pub use plan::{Plan, Progress};
use std::sync::atomic::{AtomicBool, Ordering};

const STACK: usize = 1 << 20;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub seed: u64,
    /// First proposal. Keep the end at or below 2^31 per seed.
    pub start: u64,
    pub batches: u32,
    pub batch_size: usize,
    pub threads: usize,
    /// Training buffers and worker stacks in MiB. Excludes system overhead.
    pub max_memory_mb: usize,
    pub rule: Rule,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            seed: 42,
            start: 0,
            batches: 128,
            batch_size: 1024,
            threads: 8,
            max_memory_mb: 512,
            rule: Rule::Linear,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    /// Number of deals on which this player visited the row, including
    /// choices they would never take under the current strategy.
    pub visits: u32,
    pub updates: u32,
    mass: f64,
    len: u8,
    total: [f64; ACTIONS],
}

impl Class {
    /// No recommendation without observations or a positive own reach.
    pub fn strategy(&self) -> Option<&[f64]> {
        (self.visits > 0 && self.mass > 0.).then_some(&self.total[..self.len as usize])
    }

    /// Averaged probability of the acting player's own preceding moves,
    /// with this class. Does not include opponents or cards.
    pub fn own_reach(&self) -> f64 {
        self.mass
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Decision {
    pub actor: usize,
    pub actions: Vec<Action>,
    /// All 169 classes, in [crate::table::heads_up::class_index] order.
    pub classes: Vec<Class>,
}

pub struct Profile {
    game: Game,
    options: Options,
    book: Book,
}

impl Profile {
    pub fn game(&self) -> &Game {
        &self.game
    }
    pub fn options(&self) -> Options {
        self.options
    }
    pub fn rows(&self) -> usize {
        self.book.len()
    }

    /// Follow a public sequence. Recover each class's average through
    /// the last batch, even when its last observation came much earlier.
    pub fn decision(&self, line: &[Action]) -> Result<Decision, &'static str> {
        let mut pos = Position::new(&self.game)?;
        let mut prior = Vec::with_capacity(line.len().min(81));
        for &a in line {
            let actor = pos.actor().ok_or("The hand is already complete.")?;
            let i = pos
                .choices()
                .position(|(x, _)| x == a)
                .ok_or("Action not offered at this decision.")?;
            prior.push((actor, pos.history(), pos.choices().count(), i));
            pos = pos.play(actor, a)?;
        }
        let actor = pos
            .actor()
            .ok_or("Choose a decision before betting ends.")?;
        let actions: Vec<_> = pos.choices().map(|(a, _)| a).collect();
        let root = self.options.rule.mass(self.options.batches);
        let classes = (0..CLASSES as u8)
            .map(|h| {
                let mut clock = root;
                for &(seat, key, len, a) in &prior {
                    if seat == actor {
                        clock = self.book.average(key, h, len, clock).total[a];
                    }
                }
                let mut row = self.book.average(pos.history(), h, actions.len(), clock);
                let sum = row.total.iter().sum::<f64>();
                if sum > 0. {
                    for p in &mut row.total {
                        *p /= sum;
                    }
                }
                row.mass /= root;
                row
            })
            .collect();
        Ok(Decision {
            actor,
            actions,
            classes,
        })
    }
}

// The full-deck sampler reserves 256 outputs per proposal in the low
// half of the SplitMix stream. Each seat gets 2^28 outputs in the high
// half. Even a full trace draws at most (1 + 7 * 262144) * 81 actions.
fn action_seed(seed: u64, proposal: u64, seat: usize) -> u64 {
    let first = (1 << 63) | (proposal << 32) | ((seat as u64) << 28);
    seed.wrapping_add(first.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

/// Batched simultaneous updates. Each proposal gives all seats the
/// same private hands and showdown, with separate opponent draws.
pub fn train(game: &Game, o: Options, stop: &AtomicBool) -> Result<Option<Profile>, String> {
    train_with_progress(game, o, stop, |_| {})
}

pub fn train_with_progress(
    game: &Game,
    o: Options,
    stop: &AtomicBool,
    mut progress: impl FnMut(Progress),
) -> Result<Option<Profile>, String> {
    if stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let Plan {
        lanes,
        capacity,
        bytes,
        ..
    } = Plan::new(game, o)?;
    let seats = game.stacks.len();
    let root = Position::new(game)?;
    let mut visits = 0;
    let mut book = Book::new(o.rule, o.batches, bytes)?;
    let mut traces = (0..lanes)
        .map(|_| Trace::new(capacity))
        .collect::<Result<Vec<_>, _>>()?;
    let mut ids = vec![0u32; capacity];
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(o.threads)
        .stack_size(STACK)
        .build()
        .map_err(|e| e.to_string())?;
    let mut sampler = Sampler::uniform(seats, o.seed, o.start)?;
    for t in 1..=o.batches {
        let Some(batch) = sampler.next_batch(o.batch_size, &pool, stop)? else {
            return Ok(None);
        };
        let play = |p: Position, h: usize, w: &mut [f64]| book.current(p.history(), h as u8, w);
        // Lane boundaries and reduction order are independent of worker count.
        use rayon::prelude::*;
        pool.install(|| {
            traces
                .par_iter_mut()
                .enumerate()
                .try_for_each(|(i, trace)| {
                    trace.visits.clear();
                    for j in i * o.batch_size / lanes..(i + 1) * o.batch_size / lanes {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        let proposal = batch.proposals.start + j as u64;
                        for player in 0..seats {
                            trace.append(
                                root,
                                &batch.deals[j],
                                player,
                                action_seed(o.seed, proposal, player),
                                &play,
                            )?;
                        }
                    }
                    Ok::<_, &'static str>(())
                })
        })?;
        for trace in &traces {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            book.add(trace, &mut ids, t, o.batch_size)?;
            visits += trace.visits().len() as u64;
        }
        progress(Progress {
            batch: t,
            deals: u64::from(t) * o.batch_size as u64,
            rows: book.len(),
            visits,
        });
    }
    Ok((!stop.load(Ordering::Relaxed)).then(|| Profile {
        game: game.clone(),
        options: o,
        book,
    }))
}
