//! Conditional prices on a line where no more decisions are possible.
mod cards;
pub use cards::{CardBreakdown, CardPrice, Distribution};

use super::{
    Board, Card, Profile, QueryCost, Storage, check, orders::STACK, read::Totals, runouts::Forced,
};
use chop_solver::equity::{COMBOS, combo_index};
use rayon::prelude::*;
use std::sync::atomic::AtomicBool;

impl super::Cards {
    /// Select hands from an existing range for observation only. Class
    /// expressions are intersected with the seat and visible board.
    /// Filtering preserves the input weights, so reject new ones here.
    pub fn matching_hands(
        &self,
        seat: usize,
        board: &[Card],
        text: &str,
    ) -> Result<Vec<[Card; 2]>, String> {
        let range = self.hands().get(seat).ok_or("unknown seat")?;
        if self.lookup(board).is_none() {
            return Err("this board does not match the study".into());
        }
        if text.contains(':') {
            return Err("choose hands without weights, for example KhJd or KJo".into());
        }
        let chosen = super::range::read(text)?;
        let hands = range
            .iter()
            .map(|h| h.cards)
            .filter(|&[a, b]| {
                !board.contains(&a) && !board.contains(&b) && chosen[combo_index(a, b)] > 0.
            })
            .collect::<Vec<_>>();
        if hands.is_empty() {
            return Err("no available hand matches this seat and board".into());
        }
        Ok(hands)
    }
}

/// Observe only these starting hands at one zero-based seat. The
/// restricted population retains its original relative range weights.
#[derive(Clone, Copy, Debug)]
pub struct HandFilter<'a> {
    pub seat: usize,
    pub hands: &'a [[Card; 2]],
}

impl HandFilter<'_> {
    fn apply(
        self,
        board: &[Card],
        cards: &super::Cards,
        initial: &mut [Vec<f64>; 3],
        reach: &mut [Vec<f64>; 3],
    ) -> Result<(), String> {
        let Some(hands) = cards.hands().get(self.seat) else {
            return Err("choose seat 0, 1 or 2".into());
        };
        if self.hands.is_empty() || self.hands.len() > hands.len() {
            return Err("choose a nonempty subset of the seat’s hands".into());
        }
        let key = |[a, b]: [Card; 2]| combo_index(a.min(b), a.max(b));
        let mut keep = [false; COMBOS];
        for &[a, b] in self.hands {
            if a >= 52 || b >= 52 || a == b || board.contains(&a) || board.contains(&b) {
                return Err("choose two different cards outside the board".into());
            }
            if std::mem::replace(&mut keep[key([a, b])], true) {
                return Err("choose each hand only once".into());
            }
        }
        let mut found = 0;
        for (i, h) in hands.iter().enumerate() {
            if keep[key(h.cards)] {
                found += 1;
            } else {
                initial[self.seat][i] = 0.;
                reach[self.seat][i] = 0.;
            }
        }
        if found != self.hands.len() {
            return Err("one or more hands are outside the seat’s range".into());
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct FinalBoard {
    pub board: Board,
    /// Chance given this betting line. None if nobody plays the line.
    pub probability: Option<f64>,
    /// Net ticks from the beginning of the study, conditional on both
    /// the line and final board. None if their joint reach is zero.
    pub net: Option<[f64; 3]>,
}

#[derive(Debug)]
pub struct RunoutReport {
    /// Board when betting stopped, in street order.
    pub visible: Board,
    /// Worker count and payload selected for this query.
    pub cost: QueryCost,
    /// Probability of this line given the visible board, as in [super::Outcome].
    pub reach: Option<f64>,
    /// Conditional average net ticks, including side pots.
    pub net: Option<[f64; 3]>,
    /// Boards allowed by the initial ranges, including those eliminated
    /// by the betting. On the flop each unordered pair occurs just once.
    pub rows: Vec<FinalBoard>,
}

fn average(values: [f64; 3], mass: f64) -> Option<[f64; 3]> {
    (mass > 0.).then(|| values.map(|v| v / mass))
}

#[derive(Clone, Copy, Default)]
struct Sample {
    prior: f64,
    mass: f64,
    net: [f64; 3],
}

impl<T: Storage> Profile<T> {
    fn runout_plan(&self, node: usize, board: &[Card]) -> Result<(usize, Forced, Board), String> {
        let game = &self.game;
        let block = game.map.blocks.get(node).ok_or("unknown betting node")?;
        if block.actor.is_some()
            || block.len == 5
            || game.tree().node(node).unwrap().live_mask().count_ones() < 2
        {
            return Err("choose a contested showdown before the river".into());
        }
        let cards = game.cards();
        let visible = cards
            .lookup(board)
            .filter(|_| board.len() == block.len)
            .ok_or("supply the board in order up to the end of betting")?;
        let forced = Forced::new(visible);
        Ok((block.first, forced, visible))
    }

    /// Upper bound for an ordinary or hand-filtered report. Includes
    /// the returned rows, one private pool and the shared game and policy.
    pub fn outcome_cost(
        &self,
        node: usize,
        board: &[Card],
        workers: usize,
        memory_mib: usize,
    ) -> Result<QueryCost, String> {
        let (_, forced, _) = self.runout_plan(node, board)?;
        self.outcome_budget(forced, workers, memory_mib)
    }

    fn outcome_budget(
        &self,
        forced: Forced,
        workers: usize,
        memory_mib: usize,
    ) -> Result<QueryCost, String> {
        if !(1..=32).contains(&workers) {
            return Err("use 1–32 card workers".into());
        }
        let game = &self.game;
        let cards = game.cards();
        let count = forced.count();
        let load = game.table.work(game.stats());
        let n = cards.hands().iter().map(Vec::len).sum::<usize>();
        let lane = size_of::<[Vec<f64>; 3]>() + n * size_of::<f64>();
        let fixed = game.profile_bytes()
            + size_of::<RunoutReport>()
            + 2 * lane
            + size_of::<[bool; COMBOS]>()
            + count * (size_of::<FinalBoard>() + size_of::<Sample>());
        let worker = size_of::<Totals>() + load.bytes(1) + usize::from(load.by_hand) * lane;
        if !(1..=4096).contains(&memory_mib) || fixed + worker > memory_mib << 20 {
            return Err(format!(
                "the runout report needs {} MiB. Use 1–4096 MiB or a smaller tree.",
                (fixed + worker).div_ceil(1 << 20)
            ));
        }
        let units = if load.by_hand { n } else { cards.triples() };
        let useful = (units * count / 8_000).max(1);
        let affordable = ((memory_mib << 20) - fixed) / (worker + STACK);
        let workers = workers.min(useful).min(affordable.max(1));
        let bytes = fixed + workers * (worker + if workers > 1 { STACK } else { 0 });
        Ok(QueryCost { workers, bytes })
    }

    /// Price the remaining cards after a contested flop or turn terminal.
    /// Supply exactly the cards visible when betting ended. A player who
    /// has folded still blocks two cards. No strategy is retrained.
    pub fn forced_outcomes(
        &self,
        node: usize,
        board: &[Card],
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<RunoutReport, String> {
        self.forced_outcomes_with_workers(node, board, 1, memory_mib, cancel)
    }

    /// As [Self::forced_outcomes], splitting independent final cards across
    /// a private pool. Reduction is always in the same deck order.
    pub fn forced_outcomes_with_workers(
        &self,
        node: usize,
        board: &[Card],
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<RunoutReport, String> {
        self.filtered_outcomes(node, board, None, workers, memory_mib, cancel)
    }

    /// Condition both the initial deals and the strategy-weighted line
    /// on the selected hands. A selected player may already have folded.
    /// Other players keep their existing strategies and private information.
    pub fn filtered_outcomes(
        &self,
        node: usize,
        board: &[Card],
        filter: Option<HandFilter<'_>>,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<RunoutReport, String> {
        check(cancel)?;
        let (terminal, forced, visible) = self.runout_plan(node, board)?;
        let cost = self.outcome_budget(forced, workers, memory_mib)?;
        let game = &self.game;
        let cards = game.cards();
        let count = forced.count();
        let mut reach = self.reaches(node, board);
        let initial = if let Some(filter) = filter {
            let mut base = self.reaches(0, board);
            filter.apply(board, cards, &mut base, &mut reach)?;
            Some(base)
        } else {
            None
        };
        let mut samples = vec![Sample::default(); count];
        let sample = |(i, out): (usize, &mut Sample)| -> Result<(), String> {
            check(cancel)?;
            let public = forced.board(cards, i);
            let t = game
                .table
                .totals(Some(terminal), public, &reach, initial.as_ref(), cancel)?;
            *out = Sample {
                prior: t.prior,
                mass: t.mass,
                net: t.net,
            };
            Ok(())
        };
        if cost.workers == 1 {
            samples.iter_mut().enumerate().try_for_each(sample)?;
        } else {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(cost.workers)
                .stack_size(STACK)
                .build()
                .map_err(|e| e.to_string())?;
            pool.install(|| samples.par_iter_mut().enumerate().try_for_each(sample))?;
        }
        let mut rows = Vec::with_capacity(count);
        let (mut prior, mut mass) = (0., 0.);
        let mut net = [0.; 3];
        // Each triple of private hands leaves the same number of legal
        // continuations. This common divisor cancels when normalizing.
        for (i, t) in samples.into_iter().enumerate() {
            let board = forced.board(cards, i);
            if t.prior == 0. {
                continue;
            }
            prior += t.prior;
            mass += t.mass;
            for (v, x) in net.iter_mut().zip(t.net) {
                *v += x;
            }
            rows.push(FinalBoard {
                board,
                probability: Some(t.mass),
                net: average(t.net, t.mass),
            });
        }
        for row in &mut rows {
            row.probability = (mass > 0.).then(|| row.probability.unwrap() / mass);
        }
        check(cancel)?;
        Ok(RunoutReport {
            visible,
            cost,
            reach: (prior > 0.).then(|| (mass / prior).min(1.)),
            net: average(net, mass),
            rows,
        })
    }
}
