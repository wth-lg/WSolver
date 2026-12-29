//! Price a terminal on one known final board without a private-deal table.
use super::{Card, Cards, check, mass::Pool, orders::ORDERS};
use crate::table::{deals::rank_on_board, streets::Node};
use std::{cmp::Ordering, sync::atomic::AtomicBool};

pub(super) struct Pay {
    coeff: [[[f64; 3]; 3]; 3],
}

impl Pay {
    pub(super) fn new(node: Node<'_>) -> Result<Self, String> {
        if node.bets().len() != 3 || node.actor().is_some() {
            return Err("choose a terminal with exactly three seats".into());
        }
        // Index the next two seats clockwise, relative to the held hand.
        // The order of two opponents who both beat (or both lose to) that
        // hand cannot change its share. Check that assumption at every pot.
        let mut matches = [[[None; 3]; 3]; 3];
        for order in ORDERS {
            let net = node.settle(&order)?.net;
            for s in 0..3 {
                let class = |offset: usize| match order[s].cmp(&order[(s + offset) % 3]) {
                    Ordering::Less => 0,
                    Ordering::Greater => 1,
                    Ordering::Equal => 2,
                };
                let entry = &mut matches[s][class(1)][class(2)];
                if entry.replace(net[s]).is_some_and(|prior| prior != net[s]) {
                    return Err("this payout depends on the ordering of the opposing hands".into());
                }
            }
        }
        // Write the 3x3 grid in the basis [all, weaker, tied] on each
        // axis. Grid cell (0,0) is the baseline even for folded seats.
        let coeff = matches.map(|grid| {
            let v = |i: usize, j: usize| grid[i][j].unwrap() as f64;
            std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    let mut d = v(i, j);
                    if i != 0 {
                        d -= v(0, j);
                    }
                    if j != 0 {
                        d -= v(i, 0);
                    }
                    if i != 0 && j != 0 {
                        d += v(0, 0);
                    }
                    d
                })
            })
        });
        Ok(Self { coeff })
    }
}

struct Entry {
    rank: u32,
    seat: u8,
    cards: [Card; 2],
    index: u16,
}

pub(super) struct Ranked(Vec<Entry>);

impl Ranked {
    pub(super) fn new(cards: &Cards, board: &[Card], cancel: &AtomicBool) -> Result<Self, String> {
        let score = rank_on_board(board);
        let mut sorted = Vec::with_capacity(cards.hands.iter().map(Vec::len).sum());
        for (seat, range) in cards.hands.iter().enumerate() {
            check(cancel)?;
            for (i, h) in range.iter().enumerate() {
                if h.cards.iter().any(|c| board.contains(c)) {
                    continue;
                }
                sorted.push(Entry {
                    rank: score(h.cards),
                    seat: seat as u8,
                    index: i as u16,
                    cards: h.cards,
                });
            }
        }
        sorted.sort_unstable_by_key(|e| (e.rank, e.seat, e.index));
        Ok(Self(sorted))
    }

    pub(super) fn values(
        &self,
        pay: &Pay,
        reach: [&[f64]; 3],
        mut out: [&mut [f64]; 3],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let mut all = Pool::new();
        let mut weak = Pool::new();
        let mut ties = Pool::new();
        for target in &mut out {
            target.fill(0.);
        }
        let add = |pool: &mut Pool, e: &Entry| {
            let s = usize::from(e.seat);
            pool.add(s, e.cards, reach[s][usize::from(e.index)]);
        };
        for e in &self.0 {
            add(&mut all, e);
        }
        for group in self.0.chunk_by(|x, y| x.rank == y.rank) {
            check(cancel)?;
            for e in group {
                add(&mut ties, e);
            }
            for e in group {
                let s = usize::from(e.seat);
                out[s][usize::from(e.index)] =
                    Pool::payoff([&all, &weak, &ties], s, e.cards, &pay.coeff[s]);
            }
            for e in group {
                add(&mut weak, e);
            }
            ties.clear(group.iter().map(|e| (usize::from(e.seat), e.cards)));
        }
        Ok(())
    }
}

impl Cards {
    /// On one complete board, return counterfactual **net ticks** for
    /// each private hand at a three-seat terminal. Provide reaches and
    /// output slices in [Cards::hands] order. A reach is the hand's range
    /// weight times that seat's probability of playing the given line.
    ///
    /// Each value sums over compatible opposing hands with the product
    /// of their reaches. Excludes own reach, board chance and normalization.
    /// For an early all-in this prices only the supplied final board.
    /// Use [Cards::opposing_mass] as a denominator for a conditional value
    /// when the opposing mass is positive. Ignore outputs after an error.
    pub fn showdown_values(
        &self,
        node: Node<'_>,
        board: &[Card],
        reach: [&[f64]; 3],
        out: [&mut [f64]; 3],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        check(cancel)?;
        if self.lookup(board).and_then(|b| b.showdown()).is_none() {
            return Err("supply all five cards in deal order including the starting board".into());
        }
        for (i, hands) in self.hands.iter().enumerate() {
            if reach[i].len() != hands.len()
                || out[i].len() != hands.len()
                || reach[i].iter().any(|p| !(0.0..=1.0).contains(p))
            {
                return Err("use one finite reach in 0–1 and one output per starting hand".into());
            }
        }
        let pay = Pay::new(node)?;
        Ranked::new(self, board, cancel)?.values(&pay, reach, out, cancel)
    }
}
