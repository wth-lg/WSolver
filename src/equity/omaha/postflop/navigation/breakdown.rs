//! Explore a subset of one player's reached hands without changing the game.

mod filter;
mod values;
pub use filter::{Draw, Filter, MadeHand, Strength};
pub use values::{GroupValue, MoveValue};

use super::{Holding, replay::Sum};
use crate::equity::omaha::{
    deals::MAX_HANDS,
    profile::{Board, Draws, Made},
};
use chop_solver::cards::Card;

#[derive(Debug)]
pub struct Row {
    /// Index in the explorer, including any skipped zero-share rows.
    pub source: usize,
    pub cards: [Card; 4],
    pub share: f64,
    pub made: Made,
    pub draws: Draws,
}

/// Two different conditional probabilities for one action.
#[derive(Clone, Copy, Debug)]
pub struct Rate {
    /// How often this group takes the action. Absent for an empty group.
    pub within: Option<f64>,
    /// Share of this action coming from the group. Absent for an unplayed action.
    pub contribution: Option<f64>,
}

#[derive(Debug)]
pub struct Group {
    /// Indices in [Breakdown::rows], in the same order as the game.
    pub members: Vec<usize>,
    pub share: f64,
    /// Tree order, including moves with no probability mass.
    pub actions: Vec<Rate>,
}

#[derive(Debug)]
pub struct Breakdown {
    rows: Vec<Row>,
    /// Dense row-major joint probabilities of a holding and a move.
    mass: Vec<f64>,
    totals: Vec<f64>,
}

fn probability(p: f64) -> bool {
    (0.0..=1.0 + 1e-12).contains(&p)
}

impl Breakdown {
    /// Use conditional line shares from [Holding], which already reflect
    /// both players' cards and earlier actions. Raw input weights would
    /// count some of that information twice.
    pub fn new<M>(board: &[Card], hands: &[Holding<'_, M>]) -> Result<Self, String> {
        if hands.is_empty() || hands.len() > MAX_HANDS {
            return Err("Expected a supported Omaha range.".into());
        }
        let count = hands[0].policy.len();
        // Fold and call, plus the raise menu and one possible all-in.
        if !(1..=crate::pot_limit::MAX_SIZES + 3).contains(&count) {
            return Err("Expected a legal number of Omaha actions.".into());
        }
        let board = Board::new(board)?;
        let table = board.draws();
        let mut rows = Vec::with_capacity(hands.len());
        let mut mass = Vec::with_capacity(count * hands.len());
        let mut totals = vec![Sum::default(); count];
        let mut all = Sum::default();
        for (source, h) in hands.iter().enumerate() {
            if !probability(h.share) {
                return Err("Invalid line share.".into());
            }
            if h.share == 0. {
                continue;
            }
            if h.policy.len() != count
                || !h.policy.iter().copied().all(probability)
                || (h.policy.iter().sum::<f64>() - 1.).abs() > 1e-9
            {
                return Err("Expected a strategy for every reached hand.".into());
            }
            let cards = h.combo.cards;
            let (made, draws) = table.inspect(cards)?;
            rows.push(Row {
                source,
                cards,
                share: h.share,
                made,
                draws,
            });
            all.add(h.share);
            for (p, sum) in h.policy.iter().zip(&mut totals) {
                let m = h.share * p;
                if m == 0. && *p > 0. {
                    return Err("A positive action share is too small to represent.".into());
                }
                mass.push(m);
                sum.add(m);
            }
        }
        if (all.total() - 1.).abs() > 1e-9 {
            return Err("Expected the acting player's whole range.".into());
        }
        Ok(Self {
            rows,
            mass,
            totals: totals.into_iter().map(Sum::total).collect(),
        })
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn group(&self, mut matches: impl FnMut(&Row) -> bool) -> Group {
        let mut members = Vec::new();
        let mut sum = Sum::default();
        let mut moves = vec![Sum::default(); self.totals.len()];
        for (i, row) in self.rows.iter().enumerate() {
            if matches(row) {
                members.push(i);
                sum.add(row.share);
                let from = i * moves.len();
                for (m, &p) in moves.iter_mut().zip(&self.mass[from..]) {
                    m.add(p);
                }
            }
        }
        let share = sum.total();
        let actions = moves
            .into_iter()
            .zip(&self.totals)
            .map(|(m, &total)| {
                let joint = m.total();
                Rate {
                    within: (share > 0.).then(|| joint / share),
                    contribution: (total > 0.).then(|| joint / total),
                }
            })
            .collect();
        Group {
            members,
            share,
            actions,
        }
    }
}
