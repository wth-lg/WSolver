//! External-sampling CFR from the first move or a fixed line. One frozen
//! profile per batch, with counterfactual changes for every player.
//! No postflop bets, rake, or claim of multi-player convergence.
mod feed;
pub use feed::Dealing;
use feed::{Feed, Weights};
mod book;
pub(super) mod direct;
pub use direct::{Assignment, Direct};
mod draw;
pub use draw::{Deals, Draws};
mod reach;
pub use reach::{Reach, Step};
mod price;
pub use price::{
    Challenge, Chart, ClassPrice, Estimate, Payoff, Pricing, Review, Scenario, Signal, TestedHand,
    Values,
};
mod route;
pub use route::{Refit, Route, Schedule, Stage};
mod plan;
use super::{
    History, Position, Trace, Visit,
    trace::{ACTIONS, Branch, Hands},
};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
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
    fixed: Reach,
    accepted: u64,
    effective: f64,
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

    /// Seats, payments and action history where this fit began.
    pub fn start(&self) -> Position<'_> {
        start_at(&self.game, &self.fixed).expect("validated line")
    }
    pub fn fixed(&self) -> &Reach {
        &self.fixed
    }
    pub fn accepted(&self) -> u64 {
        self.accepted
    }
    /// Sum of squared-normalized deal weights, inverted. This is a
    /// property of the random draws, not an accuracy bound on the strategy.
    pub fn effective(&self) -> f64 {
        self.effective
    }

    /// First proposal after this fit. Use the same seed for disjoint follow-ups.
    pub fn next(&self) -> u64 {
        self.options.start + u64::from(self.options.batches) * self.options.batch_size as u64
    }

    /// Follow public actions relative to this fit's starting position. Recover each class's average through
    /// the last batch, even when its last observation came much earlier.
    pub fn decision(&self, line: &[Action]) -> Result<Decision, &'static str> {
        let mut pos = self.start();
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
    progress: impl FnMut(Progress),
) -> Result<Option<Profile>, String> {
    Position::new(game)?;
    run(
        game,
        Reach::empty(game.stacks.len()),
        o,
        Dealing::Reject,
        stop,
        progress,
    )
}

impl Profile {
    /// Train a separate continuation. Earlier actions, including any
    /// fallback probabilities, stay fixed. Gains here cannot certify an
    /// improvement from the start of the original game.
    pub fn train_from(
        &self,
        line: &[Action],
        o: Options,
        stop: &AtomicBool,
        progress: impl FnMut(Progress),
    ) -> Result<Option<Profile>, String> {
        self.focus(line, o, Dealing::Reject, stop, progress)
    }

    /// Like [Self::train_from], with explicit control of the proposal law.
    pub fn focus(
        &self,
        line: &[Action],
        o: Options,
        dealing: Dealing,
        stop: &AtomicBool,
        progress: impl FnMut(Progress),
    ) -> Result<Option<Profile>, String> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if o.seed != self.options.seed || o.start < self.next() {
            return Err("Use the same seed and fresh proposals after the earlier training.".into());
        }
        let fixed = self.reach(line)?;
        run(&self.game, fixed, o, dealing, stop, progress)
    }
}

fn start_at<'a>(game: &'a Game, fixed: &Reach) -> Result<Position<'a>, &'static str> {
    fixed
        .steps()
        .iter()
        .try_fold(Position::new(game)?, |p, x| p.play(x.seat, x.action))
}

fn run(
    game: &Game,
    fixed: Reach,
    o: Options,
    dealing: Dealing,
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
        prefix,
        ..
    } = Plan::new(game, o)?;
    let seats = game.stacks.len();
    let root = start_at(game, &fixed)?;
    let mut accepted = 0;
    let mut visits = 0;
    let tree = Branch::prefix(root, prefix)?;
    let mut book = Book::new(o.rule, o.batches, bytes, root)?;
    let mut traces = (0..lanes)
        .map(|_| Trace::new(capacity))
        .collect::<Result<Vec<_>, _>>()?;
    let mut ids = vec![0u32; capacity];
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(o.threads)
        .stack_size(STACK)
        .build()
        .map_err(|e| e.to_string())?;
    let mut sampler = Feed::new(&fixed, o, dealing)?;
    let mut weights = vec![Weights::default(); lanes];
    for t in 1..=o.batches {
        let Some(batch) = sampler.take(o.batch_size, &pool, stop)? else {
            return Ok(None);
        };
        let size = batch.len();
        let start = o.start + u64::from(t - 1) * o.batch_size as u64;
        accepted += size as u64;
        let play = |p: Position, h: usize, w: &mut [f64]| book.current(p.history(), h as u8, w);
        // Lane boundaries and reduction order are independent of worker count.
        use rayon::prelude::*;
        pool.install(|| {
            traces
                .par_iter_mut()
                .zip(&mut weights)
                .enumerate()
                .try_for_each(|(i, (trace, w))| {
                    trace.visits.clear();
                    for j in i * size / lanes..(i + 1) * size / lanes {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        let proposal = start + j as u64;
                        let (deal, scale) = batch.get(j, o.seed, proposal)?;
                        w.add(scale);
                        let deal = Hands::new(&deal);
                        let first = trace.visits().len();
                        for player in 0..seats {
                            if root.state.active & (1 << player) == 0 {
                                continue;
                            }
                            trace.append(
                                root,
                                &deal,
                                player,
                                action_seed(o.seed, proposal, player),
                                &play,
                                &tree,
                            )?;
                        }
                        if scale != 1. {
                            trace.scale(first, scale);
                        }
                    }
                    Ok::<_, &'static str>(())
                })
        })?;
        for trace in &traces {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            // Fixed proposal denominator. A rejected deal contributes
            // zero changes. Even an empty batch has the full average weight.
            book.add(trace, &mut ids, t, o.batch_size)?;
            visits += trace.visits().len() as u64;
        }
        progress(Progress {
            batch: t,
            accepted,
            effective: Weights::effective(&weights, accepted),
            deals: u64::from(t) * o.batch_size as u64,
            rows: book.len(),
            visits,
        });
    }
    if stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if accepted == 0 {
        return Err(
            "No compatible private hands. Increase the deal count or shorten the line.".into(),
        );
    }
    Ok(Some(Profile {
        game: game.clone(),
        options: o,
        book,
        fixed,
        accepted,
        effective: Weights::effective(&weights, accepted),
    }))
}
