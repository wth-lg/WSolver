//! Heads-up PLO4 high. Use [FlopStudy] when both players have chips left.
//!
//! At a preflop all-in, each disjoint pair leaves 44 cards. All unordered
//! five-card boards are equally likely. There are no known dead cards,
//! later betting or rake.
//!
//! Pass two lists of distinct holdings (e.g. from [super::parse_range]).
//! Weights may include the likelihood of prior actions. Put BTN first to
//! read BTN's share against an assumed BB shove range via `overall.equity()`.

mod flop;
pub use flop::FlopStudy;

use super::{Card, Combo, Outcome, mask, select};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub const MAX_HANDS: usize = 64;
pub const MAX_PAIRS: usize = 256;
pub const BOARDS_PER_PAIR: u32 = 44 * 43 * 42 * 41 * 40 / 120;
const TRIPLES: usize = 44 * 43 * 42 / 6;
const STACK: usize = 2 << 20;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Private workers, 1 to 16. At most one per compatible pair.
    pub threads: usize,
    /// Lower the hard [MAX_PAIRS] bound on compatible pairs.
    pub max_pairs: usize,
    /// Limit on [Estimate::build_bytes].
    pub max_bytes: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            threads: 2,
            max_pairs: MAX_PAIRS,
            max_bytes: 128 << 20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    /// Product of input lengths, including collisions.
    pub candidates: usize,
    pub compatible: usize,
    /// Total complete boards scored across compatible pairs.
    pub showdowns: u64,
    /// Result payload, including the original holdings.
    pub retained_bytes: usize,
    /// Result plus triple caches and requested worker stacks. Excludes
    /// caller data, allocator overhead and the Rayon runtime.
    pub build_bytes: usize,
}

/// Exact counts from the first seat's perspective.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    /// One index per seat into [Equity::ranges], in input order.
    pub hands: [usize; 2],
    /// Product of the two weights normalized over all disjoint pairs.
    pub probability: f64,
    pub wins: u32,
    pub ties: u32,
    pub losses: u32,
}

#[derive(Debug)]
pub struct Equity {
    pub estimate: Estimate,
    /// Original hands and weights, even if every opponent blocks a hand.
    pub ranges: [Vec<Combo>; 2],
    /// Compatible pairs in lexicographic order of input indices.
    pub pairs: Vec<Pair>,
    /// First seat's probabilities, conditional on a compatible deal.
    pub overall: Outcome,
}

fn compatible([left, right]: [&[Combo]; 2]) -> impl Iterator<Item = [usize; 2]> {
    left.iter().enumerate().flat_map(move |(i, a)| {
        let held = mask(&a.cards);
        right
            .iter()
            .enumerate()
            .filter_map(move |(j, b)| (held & mask(&b.cards) == 0).then_some([i, j]))
    })
}

/// Quote even if the result exceeds [MAX_PAIRS]. Validate up to [MAX_HANDS]
/// per seat before crossing ranges. No worker, allocation or ranking required.
pub fn estimate(ranges: [&[Combo]; 2], threads: usize) -> Result<Estimate, String> {
    if !(1..=16).contains(&threads) {
        return Err("Use 1 to 16 workers.".into());
    }
    for range in ranges {
        if !(1..=MAX_HANDS).contains(&range.len()) {
            return Err(format!("Use 1 to {MAX_HANDS} hands per seat."));
        }
        for (i, hand) in range.iter().enumerate() {
            if !(hand.weight > 0. && hand.weight <= 1.) {
                return Err("Expected a positive combo weight at most 1.".into());
            }
            if hand.cards.iter().any(|&c| c >= 52) || mask(&hand.cards).count_ones() != 4 {
                return Err("Expected four distinct cards in the deck.".into());
            }
            if range[..i]
                .iter()
                .any(|h| mask(&h.cards) == mask(&hand.cards))
            {
                return Err("Duplicate Omaha hand in one range.".into());
            }
        }
    }
    let compatible = compatible(ranges).count();
    if compatible == 0 {
        return Err("No compatible pair of Omaha hands.".into());
    }
    // At most 64 × 64 candidates, even for an over-budget quote.
    let [a, b] = ranges.map(<[_]>::len);
    let retained_bytes =
        size_of::<Equity>() + compatible * size_of::<Pair>() + (a + b) * size_of::<Combo>();
    Ok(Estimate {
        candidates: a * b,
        compatible,
        showdowns: compatible as u64 * u64::from(BOARDS_PER_PAIR),
        retained_bytes,
        build_bytes: retained_bytes
            + threads.min(compatible) * (STACK + TRIPLES * size_of::<Ranks>()),
    })
}

/// Enumerate synchronously. Set `cancel` and leave it set to return `Ok(None)`
/// without partial counts. Reject unrepresentably small relative pair weights.
pub fn exact(
    ranges: [&[Combo]; 2],
    options: Options,
    cancel: &AtomicBool,
) -> Result<Option<Equity>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let estimate = estimate(ranges, options.threads)?;
    let limit = options.max_pairs.min(MAX_PAIRS);
    if estimate.compatible > limit {
        return Err(format!(
            "Need {} compatible pairs ({} showdowns), limit is {limit} pairs.",
            estimate.compatible, estimate.showdowns
        ));
    }
    if estimate.build_bytes > options.max_bytes {
        return Err(format!(
            "Need {} bytes, limit is {}.",
            estimate.build_bytes, options.max_bytes
        ));
    }

    // Scale both factors before multiplying. Even the largest legal product
    // can underflow when the more frequent hands block each other.
    let weights = |[i, j]: [usize; 2]| (ranges[0][i].weight, ranges[1][j].weight);
    let scale = compatible(ranges)
        .map(weights)
        .map(|(a, b)| a.sqrt() * b.sqrt())
        .fold(0., f64::max);
    let mut pairs = Vec::with_capacity(estimate.compatible);
    let mut total = 0.;
    for hands in compatible(ranges) {
        let (a, b) = weights(hands);
        let probability = (a / scale) * (b / scale);
        total += probability;
        pairs.push(Pair {
            hands,
            probability,
            wins: 0,
            ties: 0,
            losses: 0,
        });
    }
    for pair in &mut pairs {
        pair.probability /= total;
        if !pair.probability.is_normal() {
            return Err("A compatible pair weight is too small for reliable probabilities.".into());
        }
    }

    let workers = options.threads.min(pairs.len());
    let chunk = pairs.len().div_ceil(workers);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .stack_size(STACK)
        .build()
        .map_err(|e| e.to_string())?;
    let complete = pool.install(|| {
        pairs.par_chunks_mut(chunk).try_for_each(|rows| {
            let mut cache = Vec::with_capacity(TRIPLES);
            for row in rows {
                let [i, j] = row.hands;
                let holes = [ranges[0][i].cards, ranges[1][j].cards];
                [row.wins, row.ties, row.losses] = count(holes, &mut cache, cancel)?;
            }
            Some(())
        })
    });
    if complete.is_none() || cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let mut overall = Outcome::default();
    for pair in &pairs {
        overall.win += pair.probability * f64::from(pair.wins);
        overall.tie += pair.probability * f64::from(pair.ties);
        overall.loss += pair.probability * f64::from(pair.losses);
    }
    Ok(Some(Equity {
        estimate,
        ranges: ranges.map(<[_]>::to_vec),
        pairs,
        overall: overall.normalized(),
    }))
}

#[derive(Clone, Copy)]
struct Ranks(u32, u32);

impl Ranks {
    fn best(self, other: Self) -> Self {
        Self(self.0.max(other.0), self.1.max(other.1))
    }
}

fn count(holes: [[Card; 4]; 2], cache: &mut Vec<Ranks>, cancel: &AtomicBool) -> Option<[u32; 3]> {
    let dead = mask(&holes[0]) | mask(&holes[1]);
    let mut deck = [0; 44];
    for (slot, card) in deck
        .iter_mut()
        .zip((0..52).filter(|c| dead & (1 << c) == 0))
    {
        *slot = card;
    }
    cache.clear();
    for c in 2..deck.len() {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        for b in 1..c {
            for &a in &deck[..b] {
                let board = [a, deck[b], deck[c]];
                cache.push(Ranks(
                    select(&board, holes[0]).0,
                    select(&board, holes[1]).0,
                ));
            }
        }
    }

    // For a < b < c the triple index is a + C(b,2) + C(c,3).
    let at = |a: usize, b: usize, c: usize| cache[a + b * (b - 1) / 2 + c * (c - 1) * (c - 2) / 6];
    let mut counts = [0; 3];
    for e in 4..deck.len() {
        for d in 3..e {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            for c in 2..d {
                for b in 1..c {
                    // Four triples omit a, the other six include it.
                    let prefix = at(c, d, e)
                        .best(at(b, d, e))
                        .best(at(b, c, e))
                        .best(at(b, c, d));
                    for a in 0..b {
                        let Ranks(x, y) = prefix
                            .best(at(a, d, e))
                            .best(at(a, c, e))
                            .best(at(a, c, d))
                            .best(at(a, b, e))
                            .best(at(a, b, d))
                            .best(at(a, b, c));
                        counts[0] += u32::from(x > y);
                        counts[1] += u32::from(x == y);
                        counts[2] += u32::from(x < y);
                    }
                }
            }
        }
    }
    Some(counts)
}
