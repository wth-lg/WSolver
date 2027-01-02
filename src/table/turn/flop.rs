//! A flop with two live players and the original range of each folded
//! player. No seat has seen the turn when choosing a flop action.

use super::{AtomicBool, Card, Chance, Ordering, ThreadPool, combo_cards};

mod evaluate;
mod train;
mod trial;
pub use train::Solution;
mod game;
mod inspect;
mod line;
mod linked;
pub use line::{Line, Stage};
pub use linked::Linked;
mod prepare;
mod report;
mod saved;
pub use prepare::Prepared;
mod strategy;
pub use game::Game;
pub use report::{CardReport, CardRow};
pub use saved::FlopStudy;
mod cost;
pub use cost::{Budget, Precision};
mod distribution;
pub use distribution::Distribution;

/// Reach supplied by each seat, before blocking any other player's cards.
pub struct Deal {
    flop: [Card; 3],
    seats: [usize; 2],
    rows: Vec<Vec<f64>>,
}

pub enum Draw {
    /// No legal assignment of private cards leaves this turn free.
    Blocked,
    Live {
        /// Joint mass of compatible private hands avoiding this card,
        /// relative to independent draws off the flop. Normalize across
        /// the selected turns to get a probability.
        mass: f64,
        chance: Box<Chance>,
    },
}

impl Deal {
    /// Live seats in betting order. Ranges stay in original table order.
    pub fn new(
        flop: [Card; 3],
        seats: [usize; 2],
        ranges: &[&[f64]],
    ) -> Result<Self, &'static str> {
        if flop
            .iter()
            .enumerate()
            .any(|(i, c)| *c >= 52 || flop[..i].contains(c))
        {
            return Err("Choose three different flop cards.");
        }
        if !(2..=6).contains(&ranges.len())
            || seats[0] == seats[1]
            || seats.iter().any(|&x| x >= ranges.len())
        {
            return Err("Choose two different live seats at a table with two to six players.");
        }
        let mut rows = Vec::with_capacity(ranges.len());
        for &source in ranges {
            if source.len() != 1326 || source.iter().any(|&w| !w.is_finite() || w < 0.) {
                return Err("Use 1,326 finite nonnegative weights per seat.");
            }
            let mut row = source.to_vec();
            for (i, w) in row.iter_mut().enumerate() {
                if combo_cards(i).iter().any(|c| flop.contains(c)) {
                    *w = 0.;
                }
            }
            let total = row.iter().sum::<f64>();
            if !total.is_normal() {
                return Err("A seat has no usable weight on the flop.");
            }
            for w in row.iter_mut().filter(|w| **w > 0.) {
                *w /= total;
                if !w.is_normal() {
                    return Err("A private hand is too small to represent.");
                }
            }
            rows.push(row);
        }
        Ok(Self { flop, seats, rows })
    }
    pub fn flop(&self) -> [Card; 3] {
        self.flop
    }
    pub fn seats(&self) -> [usize; 2] {
        self.seats
    }

    /// Visit one branch at a time. None indicates cancellation.
    pub fn turn(
        &self,
        card: Card,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Draw>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if card >= 52 || self.flop.contains(&card) {
            return Err("Choose a turn outside the flop.");
        }
        let mut kept = 1.;
        for row in &self.rows {
            let weight = row
                .iter()
                .enumerate()
                .filter(|(i, w)| **w > 0. && !combo_cards(*i).contains(&card))
                .map(|(_, w)| *w)
                .sum::<f64>();
            if weight == 0. {
                return Ok(Some(Draw::Blocked));
            }
            kept *= weight;
        }
        let [a, b, c] = self.flop;
        let ranges = self.rows.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let chance = match Chance::with_ranges([a, b, c, card], self.seats, &ranges, pool, stop) {
            Ok(Some(q)) => q,
            Ok(None) => return Ok(None),
            Err(e) => {
                // Do not treat a numerical rejection as a zero-weight card.
                return match possible(&ranges, card, stop) {
                    Some(false) => Ok(Some(Draw::Blocked)),
                    None if stop.load(Ordering::Relaxed) => Ok(None),
                    _ => Err(e),
                };
            }
        };
        let mass = kept * chance.compatible();
        if !mass.is_normal() {
            return Err("A legal turn is too rare to represent.");
        }
        Ok(Some(Draw::Live {
            mass,
            chance: Box::new(chance),
        }))
    }
}

// A bounded exact check only on failed branches. Unknown keeps the
// original error. Smallest supports first avoids expensive enumeration
// for fixed pairs or a blocker forced into two different hands.
fn possible(ranges: &[&[f64]], turn: Card, stop: &AtomicBool) -> Option<bool> {
    fn search(rows: &[Vec<u64>], used: u64, budget: &mut usize, stop: &AtomicBool) -> Option<bool> {
        let Some((row, tail)) = rows.split_first() else {
            return Some(true);
        };
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        for &pair in row {
            *budget = budget.checked_sub(1)?;
            if pair & used == 0 && search(tail, used | pair, budget, stop)? {
                return Some(true);
            }
        }
        Some(false)
    }
    let mut hands = ranges
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .filter(|(_, w)| **w > 0.)
                .map(|(i, _)| {
                    let [a, b] = combo_cards(i);
                    (1u64 << a) | (1u64 << b)
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    hands.sort_by_key(Vec::len);
    search(&hands, 1 << turn, &mut 1_000_000, stop)
}
