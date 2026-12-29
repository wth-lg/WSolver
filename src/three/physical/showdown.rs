//! Price a terminal on one known final board without a private-deal table.
use super::{Card, Cards, check, mass::Pool, orders::ORDERS};
use crate::table::{deals::rank_on_board, streets::Node};
use std::{cmp::Ordering, sync::atomic::AtomicBool};

/// Terminal tick payoffs indexed by each hand's strength relative to both opponents.
pub struct TerminalPay {
    pub(super) fixed: bool,
    pub(super) coeff: [[[f64; 3]; 3]; 3],
}

impl TerminalPay {
    /// Prepare one leaf for reuse across boards and iterations of a solve.
    pub fn new(node: Node<'_>) -> Result<Self, String> {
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
        let fixed = coeff
            .iter()
            .all(|m| m.iter().flatten().skip(1).all(|&d| d == 0.));
        Ok(Self { coeff, fixed })
    }
}

struct Entry {
    rank: u32,
    seat: u8,
    cards: [Card; 2],
    index: u16,
}

/// Sorted live combinations on a complete board. Does not hold reaches or private triples.
pub struct BoardRanks {
    entries: Vec<Entry>,
    sizes: [usize; 3],
}

/// Temporary storage for a single worker. Safe to reuse with different boards and ranges.
pub struct Scan {
    pub(super) all: Pool,
    weak: Pool,
    ties: Pool,
}

impl Default for Scan {
    fn default() -> Self {
        Self {
            all: Pool::new(),
            weak: Pool::new(),
            ties: Pool::new(),
        }
    }
}

impl Scan {
    /// Heap capacity of a worker's nine card-pair matrices, in bytes.
    pub const HEAP_BYTES: usize = 9 * Pool::MATRIX_BYTES;
}

impl BoardRanks {
    pub(super) fn empty(sizes: [usize; 3]) -> Self {
        Self {
            entries: Vec::new(),
            sizes,
        }
    }
    pub(super) fn bytes(hands: usize) -> usize {
        size_of::<Self>() + hands * size_of::<Entry>()
    }
    pub(super) fn validate(&self, reach: [&[f64]; 3], out: &[&mut [f64]; 3]) -> Result<(), String> {
        for (i, &n) in self.sizes.iter().enumerate() {
            if reach[i].len() != n
                || out[i].len() != n
                || reach[i].iter().any(|p| !(0.0..=1.0).contains(p))
            {
                return Err("use one finite reach in 0–1 and one output per starting hand".into());
            }
        }

        Ok(())
    }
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
        Ok(Self {
            entries: sorted,
            sizes: cards.hands.each_ref().map(Vec::len),
        })
    }

    /// Fill all three counterfactual net tick vectors as in [Cards::showdown_values].
    /// Each call overwrites all entries. Discard partial outputs on cancellation.
    pub fn values(
        &self,
        pay: &TerminalPay,
        scan: &mut Scan,
        reach: [&[f64]; 3],
        mut out: [&mut [f64]; 3],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        check(cancel)?;
        self.validate(reach, &out)?;
        for target in &mut out {
            target.fill(0.);
        }
        self.accumulate(pay, scan, reach, out, cancel)
    }

    pub(super) fn accumulate(
        &self,
        pay: &TerminalPay,
        scan: &mut Scan,
        reach: [&[f64]; 3],
        out: [&mut [f64]; 3],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let Scan { all, weak, ties } = scan;
        all.reset();
        let add = |pool: &mut Pool, e: &Entry| {
            let s = usize::from(e.seat);
            pool.add(s, e.cards, reach[s][usize::from(e.index)]);
        };
        for e in &self.entries {
            add(all, e);
        }
        if pay.fixed {
            for e in &self.entries {
                let s = usize::from(e.seat);
                out[s][usize::from(e.index)] += pay.coeff[s][0][0] * all.opponents(s, e.cards);
            }
            return Ok(());
        }
        weak.reset();
        // A complete tie group is added and cleared between cancellation checks.
        for group in self.entries.chunk_by(|x, y| x.rank == y.rank) {
            check(cancel)?;
            for e in group {
                add(ties, e);
            }
            for e in group {
                let s = usize::from(e.seat);
                out[s][usize::from(e.index)] +=
                    Pool::payoff([all, weak, ties], s, e.cards, &pay.coeff[s]);
            }
            for e in group {
                add(weak, e);
            }
            ties.clear(group.iter().map(|e| (usize::from(e.seat), e.cards)));
        }
        Ok(())
    }
}

impl Cards {
    /// Prepare one final board once, for use in [BoardRanks::values].
    pub fn board_ranks(&self, board: &[Card], cancel: &AtomicBool) -> Result<BoardRanks, String> {
        check(cancel)?;
        if self.lookup(board).and_then(|b| b.showdown()).is_none() {
            return Err("supply all five cards in deal order including the starting board".into());
        }
        BoardRanks::new(self, board, cancel)
    }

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
        let pay = TerminalPay::new(node)?;
        self.board_ranks(board, cancel)?
            .values(&pay, &mut Scan::default(), reach, out, cancel)
    }
}
