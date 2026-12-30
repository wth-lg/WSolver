//! Exact preflop Hold’em chance for [super::Tree]. Deal every seat before
//! betting, including anyone who later folds. At a called terminal we run out
//! the board with no further betting. Use [sample] for seeded chance batches.

pub mod bunching;
pub mod marked;
mod rank;
pub mod sample;
pub mod streets;

use super::MAX_SEATS;
use chop_solver::{
    cards::Card,
    equity::{BOARDS, combo_cards, combo_index, equities},
    range::{Combo, parse_range},
};
use rank::Cards;
use rayon::prelude::*;
use std::{
    collections::{BTreeMap, HashMap},
    sync::atomic::{AtomicBool, Ordering},
};

/// Cache the board masks for repeated, disjoint two-card queries. Each
/// tiebreak mask uses only the thirteen ranks. Pack in comparison order.
pub(crate) fn rank_on_board(board: &[Card]) -> impl Fn([Card; 2]) -> u32 + use<> {
    assert_eq!(board.len(), 5);
    let base = board.iter().copied().fold(Cards::default(), Cards::add);
    move |[a, b]| {
        let (class, high, kickers) = base.add(a).add(b).strength();
        (u32::from(class) << 26) | (u32::from(high) << 13) | u32::from(kickers)
    }
}

/// Candidate private pairs for the heads-up lookup path.
pub const MAX_PAIRS: usize = 65_536;
/// Candidate five-card boards across all private deals for three or more seats.
pub const MAX_BOARDS: usize = crate::equity::multiway::MAX_DEALS;
/// Maximum total number of stored finish orders, checked before enumeration.
pub const MAX_OUTCOMES: usize = 1_048_576;

// Weak orders for 0..=9 seats. Choose k tied winners and order the rest:
// F(0) = 1, F(n) = sum over k=1..n of C(n,k) * F(n-k).
const ORDERS: [usize; 10] = [1, 1, 3, 13, 75, 541, 4683, 47293, 545835, 7087261];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    /// Product of positive combo counts, before removing overlaps.
    pub candidates: u128,
    /// Largest candidate count satisfying both work and storage limits.
    pub limit: usize,
    pub boards_per_deal: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid(String),
    TooLarge(Estimate),
    NoDeal,
    Pool(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(s) | Self::Pool(s) => f.write_str(s),
            Self::TooLarge(e) => write!(
                f,
                "{} candidate deals exceed the limit of {}. Narrow the ranges.",
                e.candidates, e.limit
            ),
            Self::NoDeal => f.write_str("no deal gives every seat two unshared cards"),
        }
    }
}

impl std::error::Error for Error {}

/// One complete relative ordering within one private deal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub boards: u32,
    ranks: [u8; MAX_SEATS],
    seats: u8,
}

impl Outcome {
    /// Pass directly to [super::Node::settle]. Higher wins, equal ranks tie.
    /// Ranks are only comparable within this outcome.
    pub fn ranks(&self) -> &[u8] {
        &self.ranks[..self.seats as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Deal<'a> {
    /// Native combo indices in seat order. Recover cards with
    /// [combo_cards]. Only the acting seat's index identifies its private hand
    /// at a public decision.
    pub combos: &'a [u16],
    /// Product of range weights normalized over compatible private deals.
    pub probability: f64,
    /// Exact integer board counts, sorted lexicographically by rank vector.
    pub outcomes: &'a [Outcome],
    boards_per_deal: u32,
}

impl<'a> Deal<'a> {
    /// Each rank slice and its joint probability, including the private deal.
    /// The probabilities sum to this deal's weight and to one across the table.
    pub fn weighted_orders(self) -> impl ExactSizeIterator<Item = (&'a [u8], f64)> {
        let unit = self.probability / f64::from(self.boards_per_deal);
        self.outcomes
            .iter()
            .map(move |o| (o.ranks(), unit * f64::from(o.boards)))
    }
}

#[derive(Debug, PartialEq)]
struct Entry {
    combos: [u16; MAX_SEATS],
    probability: f64,
    orders: std::ops::Range<usize>,
}

/// Flat, deterministic storage with no per-visit allocation.
#[derive(Debug, PartialEq)]
pub struct Table {
    pub boards_per_deal: u32,
    seats: usize,
    entries: Vec<Entry>,
    outcomes: Vec<Outcome>,
}

impl Table {
    pub fn seats(&self) -> usize {
        self.seats
    }

    pub fn deals(&self) -> impl ExactSizeIterator<Item = Deal<'_>> {
        self.entries.iter().map(|e| Deal {
            combos: &e.combos[..self.seats],
            probability: e.probability,
            outcomes: &self.outcomes[e.orders.clone()],
            boards_per_deal: self.boards_per_deal,
        })
    }

    pub fn outcome_count(&self) -> usize {
        self.outcomes.len()
    }
}

fn parse(ranges: &[&str]) -> Result<(Vec<Vec<Combo>>, Estimate), Error> {
    let n = ranges.len();
    if !(2..=MAX_SEATS).contains(&n) {
        return Err(Error::Invalid("expected 2–9 seats".into()));
    }
    let mut hands = Vec::with_capacity(n);
    let mut candidates = 1u128;
    for (seat, text) in ranges.iter().enumerate() {
        if text.len() > 16 * 1024 {
            return Err(Error::Invalid("range exceeds 16 KiB".into()));
        }
        let combos = parse_range(text, &[])
            .map_err(|e| Error::Invalid(format!("Seat {}: {e}", seat + 1)))?;
        if combos.is_empty() {
            return Err(Error::Invalid(format!(
                "Seat {} has no positive hands",
                seat + 1
            )));
        }
        candidates *= combos.len() as u128; // At most 1326^9.
        hands.push(combos);
    }
    let remaining = 52 - 2 * n;
    let boards = (1..=5).fold(1, |v, k| v * (remaining + 1 - k) / k);
    let limit = if n == 2 {
        MAX_PAIRS.min(MAX_OUTCOMES / ORDERS[n])
    } else {
        (MAX_BOARDS / boards).min(MAX_OUTCOMES / ORDERS[n].min(boards))
    };
    Ok((
        hands,
        Estimate {
            candidates,
            limit,
            boards_per_deal: boards as u32,
        },
    ))
}

/// Check the conservative budget without loading the lookup table or ranking cards.
pub fn estimate(ranges: &[&str]) -> Result<Estimate, Error> {
    Ok(parse(ranges)?.1)
}

/// Native ranges use f32 weights and at most 16 KiB per seat. Later tokens
/// replace earlier weights. Products and probabilities use f64. Pass 1–64
/// threads. Heads-up lookups are serial. Larger games use a private pool.
/// Cancellation returns Ok(None). The native table's one-time initialization
/// runs to completion even if cancellation is requested.
pub fn exact(ranges: &[&str], threads: usize, cancel: &AtomicBool) -> Result<Option<Table>, Error> {
    if !(1..=64).contains(&threads) {
        return Err(Error::Invalid("expected 1–64 threads".into()));
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let (hands, budget) = parse(ranges)?;
    if budget.candidates > budget.limit as u128 {
        return Err(Error::TooLarge(budget));
    }
    let seats = hands.len();
    let pool = (seats > 2)
        .then(|| crate::pool(threads, &mut None))
        .transpose()
        .map_err(Error::Pool)?;
    let mut table = Table {
        seats,
        boards_per_deal: budget.boards_per_deal,
        entries: Vec::with_capacity(budget.candidates as usize),
        outcomes: Vec::new(),
    };
    let mut mass = 0.;
    let mut rounding = 0.;
    'deals: for mut index in 0..budget.candidates as usize {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut combos = [0; MAX_SEATS];
        let mut used = 0u64;
        // This common scale keeps even nine minimum positive f32 weights
        // in the normal f64 range. It cancels during normalization.
        let mut probability = 2.0f64.powi(512);
        for (id, range) in combos.iter_mut().zip(&hands) {
            let combo = range[index % range.len()];
            index /= range.len();
            let [a, b] = combo.cards;
            let mask = (1u64 << a) | (1u64 << b);
            if used & mask != 0 {
                continue 'deals;
            }
            used |= mask;
            *id = combo_index(a, b) as u16;
            probability *= f64::from(combo.weight);
        }

        let start = table.outcomes.len();
        if let Some(pool) = &pool {
            let Some(counts) = pool.install(|| enumerate(&combos[..seats], used, cancel)) else {
                return Ok(None);
            };
            for (ranks, boards) in counts {
                table.outcomes.push(Outcome {
                    ranks,
                    boards,
                    seats: seats as u8,
                });
            }
        } else {
            heads_up(&mut table.outcomes, combos[0] as usize, combos[1] as usize);
        }
        // Carry rounding error forward when many small deals follow a large one.
        let extra = probability - rounding;
        let sum = mass + extra;
        rounding = (sum - mass) - extra;
        mass = sum;
        table.entries.push(Entry {
            combos,
            probability,
            orders: start..table.outcomes.len(),
        });
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if table.entries.is_empty() {
        return Err(Error::NoDeal);
    }
    for deal in &mut table.entries {
        deal.probability /= mass;
    }
    Ok(Some(table))
}

fn heads_up(out: &mut Vec<Outcome>, a: usize, b: usize) {
    let table = equities();
    let wins = table.wins(a, b).expect("disjoint hands");
    let losses = table.wins(b, a).expect("disjoint hands");
    for (order, boards) in [
        ([0, 0], BOARDS - wins - losses),
        ([0, 1], losses),
        ([1, 0], wins),
    ] {
        if boards != 0 {
            let mut ranks = [0; MAX_SEATS];
            ranks[..2].copy_from_slice(&order);
            out.push(Outcome {
                boards,
                ranks,
                seats: 2,
            });
        }
    }
}

type Order = [u8; MAX_SEATS];

fn enumerate(ids: &[u16], used: u64, cancel: &AtomicBool) -> Option<BTreeMap<Order, u32>> {
    let hands: Vec<_> = ids.iter().map(|&id| combo_cards(id as usize)).collect();
    let deck: Vec<Card> = (0..52).filter(|&card| used & (1 << card) == 0).collect();
    // Partition sorted boards by their middle card. Each task chooses two
    // cards on either side. Reserve its histogram once, outside the board loop.
    let chunks: Option<Vec<_>> = (2..deck.len() - 2)
        .into_par_iter()
        .map(|mid| {
            let left = &deck[..mid];
            let right = &deck[mid + 1..];
            let pairs = |n: usize| n * (n - 1) / 2;
            let capacity = ORDERS[ids.len()].min(pairs(left.len()) * pairs(right.len()));
            let mut counts = HashMap::with_capacity(capacity);
            let middle = Cards::default().add(deck[mid]);
            for (i, &a) in left.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                for &b in &left[..i] {
                    let flop = middle.add(a).add(b);
                    for (j, &d) in right.iter().enumerate() {
                        let turn = flop.add(d);
                        for &e in &right[..j] {
                            *counts.entry(finish(turn.add(e), &hands)).or_insert(0u32) += 1;
                        }
                    }
                }
            }
            Some(counts)
        })
        .collect();
    let mut sorted = BTreeMap::new();
    for (order, boards) in chunks?.into_iter().flatten() {
        *sorted.entry(order).or_default() += boards;
    }
    Some(sorted)
}

fn finish(board: Cards, hands: &[[Card; 2]]) -> Order {
    let mut values = [(0, 0, 0); MAX_SEATS];
    let values = &mut values[..hands.len()];
    for (value, &[a, b]) in values.iter_mut().zip(hands) {
        *value = board.add(a).add(b).strength();
    }
    // Number of strictly weaker hands uniquely identifies an ordered tie group.
    let mut order = [0; MAX_SEATS];
    for (rank, value) in order.iter_mut().zip(values.iter()) {
        *rank = values.iter().filter(|&other| other < value).count() as u8;
    }
    order
}

#[cfg(test)]
#[test]
fn keep_second_place_even_when_the_main_pot_winner_is_unchanged() {
    use chop_solver::cards::parse_board;
    let hands = ["AcAh", "KcKs", "QdQs"].map(|s| parse_board(s).unwrap().try_into().unwrap());
    let order = |text| {
        let board = parse_board(text)
            .unwrap()
            .into_iter()
            .fold(Cards::default(), Cards::add);
        finish(board, &hands)
    };
    // Ah makes a straight flush. A fifth heart lets both other seats play the board.
    assert_eq!(order("2h3h4h5h7s")[..3], [2, 1, 0]);
    assert_eq!(order("2h3h4h5hQc")[..3], [2, 0, 1]);
    assert_eq!(order("2h3h4h5h7h")[..3], [2, 0, 0]);
}
