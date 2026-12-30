//! Conditional prices on a line where no more decisions are possible.
use super::{Board, Card, Profile, Storage, check, read::Totals, runouts::Forced};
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

impl<T: Storage> Profile<T> {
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
        check(cancel)?;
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
        let count = forced.count();
        let load = game.table.work(game.stats());
        let n = cards.hands().iter().map(Vec::len).sum::<usize>();
        let lane = size_of::<[Vec<f64>; 3]>() + n * size_of::<f64>();
        let bytes = game.profile_bytes()
            + size_of::<RunoutReport>()
            + count * size_of::<FinalBoard>()
            + size_of::<Totals>()
            + load.bytes(1)
            + (1 + usize::from(load.by_hand)) * lane;
        if !(1..=4096).contains(&memory_mib) || bytes > memory_mib << 20 {
            return Err(format!(
                "the runout report needs {} MiB. Use 1–4096 MiB or a smaller tree.",
                bytes.div_ceil(1 << 20)
            ));
        }
        let reach = self.reaches(node, board);
        let mut rows = Vec::with_capacity(count);
        let (mut prior, mut mass) = (0., 0.);
        let mut net = [0.; 3];
        // Each triple of private hands leaves the same number of legal
        // continuations. This common divisor cancels when normalizing.
        for i in 0..count {
            check(cancel)?;
            let board = forced.board(cards, i);
            let t = game
                .table
                .totals(Some(block.first), board, &reach, cancel)?;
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
            reach: (prior > 0.).then(|| (mass / prior).min(1.)),
            net: average(net, mass),
            rows,
        })
    }
}
