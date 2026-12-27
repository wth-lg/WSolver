//! Exact offline chance for a finite set of weighted Hold’em boards.
//! Selecting boards conditions even preflop play. Future cards may be restricted.
//! Deal all seats before betting and keep their cards blocked through every fold.
//! At a decision, combine [Scenario::key] with the public action history.
//! Never use the scenario index, opponents' hands or future cards in that key.

use super::{Cards, MAX_SEATS, Order, finish};
use chop_solver::{
    cards::{Card, parse_board},
    equity::{combo_cards, combo_index},
    range::Combo,
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Maximum input board strings, each at most 64 bytes.
pub const MAX_BOARDS: usize = 4096;
/// Limit before removing overlaps, including all ordered flop continuations.
pub const MAX_SCENARIOS: usize = super::MAX_OUTCOMES;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Street {
    Preflop = 0,
    Flop = 3,
    Turn = 4,
    River = 5,
}

/// The card information visible to one seat. Keys from different seats
/// or betting lines need separate decision tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub combo: u16,
    street: Street,
    cards: [Card; 5],
}

impl Key {
    /// Empty preflop, then the sorted flop followed by revealed cards in order.
    pub fn board(&self) -> &[Card] {
        &self.cards[..self.street as usize]
    }
}

/// One complete deal, including cards hidden at earlier decisions.
#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    /// Joint probability, already including every private and public weight.
    pub probability: f64,
    combos: [u16; MAX_SEATS],
    ranks: Order,
    board: [Card; 5],
    seats: u8,
}

impl Scenario {
    /// Native indices in seat order. Recover the cards with [combo_cards].
    pub fn combos(&self) -> &[u16] {
        &self.combos[..self.seats as usize]
    }

    /// Higher wins, equal ranks tie. Pass directly to [crate::table::Node::settle].
    pub fn ranks(&self) -> &[u8] {
        &self.ranks[..self.seats as usize]
    }

    /// Visible public cards, with only the first three sorted.
    pub fn board(&self, street: Street) -> &[Card] {
        &self.board[..street as usize]
    }

    /// Returns None for an absent seat. No allocation or hidden card identity.
    pub fn key(&self, seat: usize, street: Street) -> Option<Key> {
        let combo = *self.combos().get(seat)?;
        let mut cards = [0; 5];
        cards[..street as usize].copy_from_slice(self.board(street));
        Some(Key {
            combo,
            street,
            cards,
        })
    }

    fn rank(&mut self) {
        let mut hands = [[0; 2]; MAX_SEATS];
        for (hand, &id) in hands.iter_mut().zip(self.combos()) {
            *hand = combo_cards(id as usize);
        }
        let cards = self.board.into_iter().fold(Cards::default(), Cards::add);
        self.ranks = finish(cards, &hands[..self.seats as usize]);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    /// Product of positive combo counts before removing overlaps.
    pub private_deals: u128,
    /// One per explicit board, or (49 − 2n)(48 − 2n) per compatible flop.
    pub runouts_per_match: usize,
    /// Private deals × input boards × runouts per match. Compare with [MAX_SCENARIOS].
    pub candidates: u128,
    /// Maximum row buffer payload, excluding parser, workers and allocator overhead.
    pub scenario_bytes: u128,
}

struct Prior {
    cards: [Card; 5],
    mask: u64,
    weight: f32,
}

struct Inputs {
    hands: Vec<Vec<Combo>>,
    boards: Vec<Prior>,
    budget: Estimate,
}

fn parse(ranges: &[&str], boards: &[(&str, f32)]) -> Result<Inputs, String> {
    if !(1..=MAX_BOARDS).contains(&boards.len()) {
        return Err(format!("Supply 1–{MAX_BOARDS} public boards."));
    }
    let (hands, private) = super::parse(ranges).map_err(|e| e.to_string())?;
    // The native parser treats zero as removal. Distinguish explicit
    // zero from a nonzero mantissa rounded to zero during f32 parsing.
    for range in ranges {
        for token in range.split(',') {
            if let Some((_, w)) = token.split_once(':')
                && w.trim().parse::<f32>() == Ok(0.)
                && w.split_once(['e', 'E'])
                    .map_or(w, |(m, _)| m)
                    .bytes()
                    .any(|b| matches!(b, b'1'..=b'9'))
            {
                return Err("A private weight underflows f32.".into());
            }
        }
    }
    let mut priors = Vec::with_capacity(boards.len());
    let mut width = 0;
    for &(text, weight) in boards {
        if text.len() > 64 || !weight.is_finite() || weight <= 0. {
            return Err("Each board needs at most 64 bytes and a finite positive weight.".into());
        }
        let mut parsed = parse_board(text)?;
        if !matches!(parsed.len(), 3 | 5) || (width != 0 && width != parsed.len()) {
            return Err("Supply only three-card flops or only five-card runouts.".into());
        }
        width = parsed.len();
        parsed[..3].sort_unstable();
        let mut cards = [0; 5];
        cards[..width].copy_from_slice(&parsed);
        let mask = parsed.iter().fold(0u64, |m, c| m | (1u64 << c));
        priors.push(Prior {
            cards,
            mask,
            weight,
        });
    }
    priors.sort_unstable_by_key(|p| p.cards);
    if priors.windows(2).any(|w| w[0].cards == w[1].cards) {
        return Err("Duplicate public board after sorting the flop.".into());
    }
    let left = 49 - 2 * hands.len();
    let runouts_per_match = if width == 3 { left * (left - 1) } else { 1 };
    let candidates = private
        .candidates
        .checked_mul(boards.len() as u128)
        .and_then(|v| v.checked_mul(runouts_per_match as u128))
        .ok_or("Scenario count overflow.")?;
    let budget = Estimate {
        private_deals: private.candidates,
        runouts_per_match,
        candidates,
        scenario_bytes: candidates
            .checked_mul(size_of::<Scenario>() as u128)
            .ok_or("Scenario byte count overflow.")?,
    };
    Ok(Inputs {
        hands,
        boards: priors,
        budget,
    })
}

/// Validate input and project even an over-budget job without expanding deals.
/// This upper bound does not test for collisions.
pub fn estimate(ranges: &[&str], boards: &[(&str, f32)]) -> Result<Estimate, String> {
    Ok(parse(ranges, boards)?.budget)
}

fn private_deal(hands: &[Vec<Combo>], mut index: usize) -> Option<([u16; MAX_SEATS], u64, f64)> {
    let mut combos = [0; MAX_SEATS];
    let mut used = 0u64;
    // Even ten minimum positive f32 weights stay normal in f64 with
    // this common factor. It cancels when computing probabilities.
    let mut mass = 2.0f64.powi(512);
    for (id, range) in combos.iter_mut().zip(hands) {
        let combo = range[index % range.len()];
        index /= range.len();
        let [a, b] = combo.cards;
        let mask = (1u64 << a) | (1u64 << b);
        if used & mask != 0 {
            return None;
        }
        used |= mask;
        *id = combo_index(a, b) as u16;
        mass *= f64::from(combo.weight);
    }
    Some((combos, used, mass))
}

/// Cross 2–9 native weighted ranges (16 KiB each, zero weights omitted) with
/// positive board frequencies. Private weights must fit f32 without vanishing.
/// Each input must have three cards (uniform ordered continuations) or all
/// must have five (one runout each). Reordered flops count as duplicates
/// when the remaining cards match. Each legal row gets the product of all
/// weights, normalized once across the entire result. The common continuation
/// count cancels. Fail if a positive probability would round to zero.
///
/// Rows follow native range order (first seat changes fastest), then canonical
/// board order and ascending turn and river IDs. Ranking uses a private pool
/// of 1–64 threads. Cancellation returns Ok(None) without a partial result.
/// Checks bracket parsing and occur between deals, boards and rank evaluations.
pub fn exact(
    ranges: &[&str],
    boards: &[(&str, f32)],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Vec<Scenario>>, String> {
    if !(1..=64).contains(&threads) {
        return Err("Use 1–64 threads.".into());
    }
    let cancelled = || cancel.load(Ordering::Relaxed);
    if cancelled() {
        return Ok(None);
    }
    let Inputs {
        hands,
        boards,
        budget,
    } = parse(ranges, boards)?;
    if budget.candidates > MAX_SCENARIOS as u128 {
        return Err(format!(
            "{} candidate scenarios exceed {MAX_SCENARIOS}. Narrow ranges or supply fewer boards.",
            budget.candidates
        ));
    }
    if cancelled() {
        return Ok(None);
    }
    let mut rows = Vec::with_capacity(budget.candidates as usize);
    let mut smallest = f64::INFINITY;
    let mut total = 0.;
    let mut rounding = 0.;
    for index in 0..budget.private_deals as usize {
        if cancelled() {
            return Ok(None);
        }
        let Some((combos, used, mass)) = private_deal(&hands, index) else {
            continue;
        };
        for prior in &boards {
            if cancelled() {
                return Ok(None);
            }
            if used & prior.mask != 0 {
                continue;
            }
            let probability = mass * f64::from(prior.weight);
            smallest = smallest.min(probability);
            // Compensated sum over legal matches. Each has the same
            // continuation count, so apply that factor just once below.
            let extra = probability - rounding;
            let sum = total + extra;
            rounding = (sum - total) - extra;
            total = sum;
            let mut push = |board| {
                rows.push(Scenario {
                    combos,
                    board,
                    seats: hands.len() as u8,
                    ranks: [0; MAX_SEATS],
                    probability,
                })
            };
            if budget.runouts_per_match == 1 {
                push(prior.cards);
            } else {
                let free = |&c: &Card| (used | prior.mask) & (1u64 << c) == 0;
                let [a, b, c, ..] = prior.cards;
                for turn in (0..52).filter(free) {
                    for river in (0..52).filter(free) {
                        if river != turn {
                            push([a, b, c, turn, river]);
                        }
                    }
                }
            }
        }
    }
    if cancelled() {
        return Ok(None);
    }
    if rows.is_empty() {
        return Err("No compatible deal and public board.".into());
    }
    let normalizer = total * budget.runouts_per_match as f64;
    if smallest / normalizer == 0. {
        return Err("A legal scenario probability underflows f64.".into());
    }
    let pool = crate::pool(threads, &mut None)?;
    let result = pool.install(|| {
        rows.par_iter_mut().try_for_each(|row| {
            if cancelled() {
                return Err(());
            }
            row.probability /= normalizer;
            row.rank();
            Ok(())
        })
    });
    if result.is_err() || cancelled() {
        return Ok(None);
    }
    Ok(Some(rows))
}

#[test]
fn a_blocked_river_changes_mass_without_splitting_the_turn_key() {
    let ranges = ["AcAh", "KcKs,QcQs:0.5"];
    let boards = [("2h3h4h5hKc", 1.), ("4h3h2h5h7h", 2.)];
    let rows = exact(&ranges, &boards, 1, &AtomicBool::new(false))
        .unwrap()
        .unwrap();
    let mut probabilities = rows.iter().map(|row| row.probability).collect::<Vec<_>>();
    probabilities.sort_by(f64::total_cmp);
    assert_eq!(probabilities, [1. / 7., 2. / 7., 4. / 7.]);
    let key = rows[0].key(0, Street::Turn).unwrap();
    assert!(rows.iter().all(|r| r.key(0, Street::Turn) == Some(key)));
}
