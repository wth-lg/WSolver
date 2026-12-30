//! Conditional prices on a line where no more decisions are possible.
use super::{
    Board, Card, Profile, QueryCost, Storage, check, orders::STACK, read::Totals, runouts::Forced,
};
use rayon::prelude::*;
use std::sync::atomic::AtomicBool;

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
    fn runout_plan(&self, node: usize, board: &[Card]) -> Result<(usize, Forced), String> {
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
        Ok((block.first, forced))
    }

    /// Maximum payload for [Self::forced_outcomes_with_workers]. Includes
    /// the returned rows, one private pool and the shared game and policy.
    pub fn outcome_cost(
        &self,
        node: usize,
        board: &[Card],
        workers: usize,
        memory_mib: usize,
    ) -> Result<QueryCost, String> {
        let (_, forced) = self.runout_plan(node, board)?;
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
            + lane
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
        check(cancel)?;
        let (terminal, forced) = self.runout_plan(node, board)?;
        let cost = self.outcome_budget(forced, workers, memory_mib)?;
        let game = &self.game;
        let cards = game.cards();
        let count = forced.count();
        let reach = self.reaches(node, board);
        let mut samples = vec![Sample::default(); count];
        let sample = |(i, out): (usize, &mut Sample)| -> Result<(), String> {
            check(cancel)?;
            let public = forced.board(cards, i);
            let t = game.table.totals(Some(terminal), public, &reach, cancel)?;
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
            cost,
            reach: (prior > 0.).then(|| (mass / prior).min(1.)),
            net: average(net, mass),
            rows,
        })
    }
}
