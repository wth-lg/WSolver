//! Heads-up Hold’em with ordinary private and public chance. Betting may
//! continue on marked flops only. All other flops and every turn and river
//! check through. There are no extra dead cards or board weights.
//!
//! Use [Deal::all] for a preflop all-in. At a live exit use [Deal::residual]
//! for forced showdowns and each unblocked [Mark] for its own betting branch.
//! The residual cannot price deviations that add bets on unmarked boards.

use super::{BOARDS, Card, Cards, combo_cards};
use chop_solver::cards::parse_board;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const MAX_HANDS: usize = 8;
pub const MAX_FLOPS: usize = 8;
/// Unordered five-card boards for one disjoint pair.
pub const FINAL_SETS: u32 = BOARDS;
/// Unordered turn and river pairs per legal flop.
pub const TAILS: u32 = 45 * 44 / 2;
const FLOPS_PER_SET: u32 = 10;
/// Each final set has ten possible physical flops.
pub const HISTORIES: u32 = FLOPS_PER_SET * FINAL_SETS;
const STACK: usize = 512 * 1024;

/// Showdown counts from seat zero's perspective.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub wins: u32,
    pub ties: u32,
    pub losses: u32,
}

impl Counts {
    pub fn total(self) -> u32 {
        self.wins + self.ties + self.losses
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    /// Three sorted native card IDs. At a decision combine only this flop,
    /// the actor's combo and the public action history.
    pub flop: [Card; 3],
    /// Zero if blocked, otherwise [TAILS] outcomes.
    pub counts: Counts,
}

#[derive(Debug, PartialEq)]
pub struct Deal {
    /// Ordered native combo indices, as in [super::Deal].
    pub combos: [u16; 2],
    /// Joint private mass normalized over disjoint pairs before any flop.
    pub probability: f64,
    /// Out of [FINAL_SETS].
    pub all: Counts,
    /// Each count here and in the residual has joint mass
    /// `probability * count / HISTORIES`. Marks are in sorted flop order.
    pub marked: Vec<Mark>,
    /// Forced showdowns outside the marks, out of [HISTORIES].
    pub residual: Counts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    pub pairs: usize,
    /// Actual tail comparisons after blockers.
    pub runouts: usize,
    pub workers: usize,
    pub retained_bytes: usize,
    /// Includes worker stacks, the shared native lookup even when warm,
    /// and bounded input scratch. Excludes allocator and runtime overhead.
    pub build_bytes: usize,
}

fn prepare(
    ranges: &[&str],
    marks: &[&str],
    threads: usize,
) -> Result<(Vec<Mark>, Estimate), String> {
    if ranges.len() != 2 || marks.len() > MAX_FLOPS || !(1..=16).contains(&threads) {
        return Err(format!(
            "Use two seats, at most {MAX_FLOPS} marked flops and 1–16 workers."
        ));
    }
    let mut flops = Vec::with_capacity(marks.len());
    for text in marks {
        if text.len() > 64 {
            return Err("A marked flop exceeds 64 bytes.".into());
        }
        let mut flop: [Card; 3] = parse_board(text)?
            .try_into()
            .map_err(|_| "Mark exactly three cards per flop.")?;
        flop.sort_unstable();
        flops.push(Mark {
            flop,
            counts: Counts::default(),
        });
    }
    flops.sort_unstable_by_key(|m| m.flop);
    if flops.windows(2).any(|w| w[0].flop == w[1].flop) {
        return Err("Duplicate marked flop.".into());
    }
    let (hands, _) = super::parse(ranges).map_err(|e| e.to_string())?;
    if hands.iter().any(|h| h.len() > MAX_HANDS) {
        return Err(format!("Use at most {MAX_HANDS} positive hands per seat."));
    }
    // The native parser treats zero as removal. Reject accidental removal.
    for (_, w) in ranges
        .iter()
        .flat_map(|s| s.split(','))
        .filter_map(|s| s.split_once(':'))
    {
        if w.trim().parse::<f32>() == Ok(0.)
            && w.split(['e', 'E'])
                .next()
                .unwrap()
                .bytes()
                .any(|b| matches!(b, b'1'..=b'9'))
        {
            return Err("A private weight underflows f32.".into());
        }
    }

    let mut pairs = 0;
    let mut matches = 0;
    for a in &hands[0] {
        for b in &hands[1] {
            if !a.overlaps(b) {
                pairs += 1;
                matches += flops.iter().filter(|f| f.legal([a.cards, b.cards])).count();
            }
        }
    }
    if pairs == 0 {
        return Err(super::Error::NoDeal.to_string());
    }
    // At most 64 pairs and 512 marks across them. Reserve 16 MiB for
    // the two 1326² native arrays and class data, 1 MiB for parsing and
    // the temporary private table (at most 64 deals and 192 orders).
    let workers = threads.min(matches);
    let retained_bytes =
        size_of::<Vec<Deal>>() + pairs * (size_of::<Deal>() + marks.len() * size_of::<Mark>());
    let estimate = Estimate {
        pairs,
        runouts: matches * TAILS as usize,
        workers,
        retained_bytes,
        build_bytes: retained_bytes + (17 << 20) + workers * STACK,
    };
    Ok((flops, estimate))
}

/// Validate and count legal work without loading equities or starting workers.
pub fn estimate(ranges: &[&str], marks: &[&str], threads: usize) -> Result<Estimate, String> {
    Ok(prepare(ranges, marks, threads)?.1)
}

/// Two [native ranges](super::exact) with up to eight positive hands each,
/// zero to eight distinct physical flops (64 bytes each) and 1–16 workers.
/// Pair order and weights match [super::exact], even for pairs that block
/// every mark. Nonzero weights that round to zero are rejected. Enforces
/// [Estimate::build_bytes] before loading the lookup or ranking any cards.
/// Cancellation returns Ok(None) after any in-progress lookup initialization.
pub fn exact(
    ranges: &[&str],
    marks: &[&str],
    threads: usize,
    max_bytes: usize,
    cancel: &AtomicBool,
) -> Result<Option<Vec<Deal>>, String> {
    if cancel.load(Relaxed) {
        return Ok(None);
    }
    let (flops, estimate) = prepare(ranges, marks, threads)?;
    if estimate.build_bytes > max_bytes {
        return Err(format!(
            "Need {} bytes, limit is {max_bytes}.",
            estimate.build_bytes
        ));
    }
    let Some(table) = super::exact(ranges, 1, cancel).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let mut deals = Vec::with_capacity(estimate.pairs);
    for pair in table.deals() {
        let mut all = Counts::default();
        for order in pair.outcomes {
            match order.ranks() {
                [1, 0] => all.wins = order.boards,
                [0, 1] => all.losses = order.boards,
                [0, 0] => all.ties = order.boards,
                _ => return Err("Invalid heads-up finish order.".into()),
            }
        }
        deals.push(Deal {
            combos: [pair.combos[0], pair.combos[1]],
            probability: pair.probability,
            all,
            marked: flops.clone(),
            residual: Counts::default(),
        });
    }
    if estimate.workers > 0 {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(estimate.workers)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let done = pool.install(|| {
            deals.par_iter_mut().try_for_each(|deal| {
                let holes = deal.combos.map(|id| combo_cards(id as usize));
                deal.marked
                    .par_iter_mut()
                    .try_for_each(|mark| mark.count(holes, cancel))
            })
        });
        if done.is_none() {
            return Ok(None);
        }
    }
    for deal in &mut deals {
        deal.residual = deal.remainder()?;
    }
    Ok((!cancel.load(Relaxed)).then_some(deals))
}

impl Mark {
    fn legal(&self, holes: [[Card; 2]; 2]) -> bool {
        !holes.into_iter().flatten().any(|c| self.flop.contains(&c))
    }

    fn count(&mut self, holes: [[Card; 2]; 2], cancel: &AtomicBool) -> Option<()> {
        if !self.legal(holes) {
            return Some(());
        }
        let used = holes
            .into_iter()
            .flatten()
            .chain(self.flop)
            .fold(0u64, |mask, c| mask | (1 << c));
        let flop = self.flop.into_iter().fold(Cards::default(), Cards::add);
        let [a, b] = holes.map(|[x, y]| flop.add(x).add(y));
        let free = |c: &Card| used & (1 << c) == 0;
        for x in (0..52).filter(free) {
            if cancel.load(Relaxed) {
                return None;
            }
            let (left, right) = (a.add(x), b.add(x));
            for y in (0..x).filter(free) {
                match left.add(y).strength().cmp(&right.add(y).strength()) {
                    Ordering::Greater => self.counts.wins += 1,
                    Ordering::Equal => self.counts.ties += 1,
                    Ordering::Less => self.counts.losses += 1,
                }
            }
        }
        Some(())
    }
}

impl Deal {
    fn remainder(&self) -> Result<Counts, String> {
        // Subtract each distinct flop history even when the final sets overlap.
        let remaining = |get: fn(Counts) -> u32| {
            self.marked
                .iter()
                .try_fold(
                    get(self.all)
                        .checked_mul(FLOPS_PER_SET)
                        .ok_or("Showdown overflow.")?,
                    |left, m| left.checked_sub(get(m.counts)),
                )
                .ok_or("Invalid marked showdown counts.")
        };
        let residual = Counts {
            wins: remaining(|c| c.wins)?,
            ties: remaining(|c| c.ties)?,
            losses: remaining(|c| c.losses)?,
        };
        let holes = self.combos.map(|id| combo_cards(id as usize));
        let mut expected = HISTORIES;
        for mark in &self.marked {
            let tails = if mark.legal(holes) { TAILS } else { 0 };
            if mark.counts.total() != tails {
                return Err("Inconsistent marked flop count.".into());
            }
            expected -= tails; // At most eight disjoint flop events.
        }
        if self.all.total() != FINAL_SETS || residual.total() != expected {
            return Err("Inconsistent showdown totals.".into());
        }
        Ok(residual)
    }
}

#[test]
fn a_shared_final_board_has_two_distinct_marked_flop_histories() -> Result<(), String> {
    let rows = exact(
        &["AsAd:1,KcKd:0.5", "AsQc:0.75,9s9d:0.5"],
        &["2c7d9h", "As7d6s"],
        1,
        32 << 20,
        &AtomicBool::new(false),
    )?
    .unwrap();
    // Only kings versus nines can see both marks, including the same
    // final set 2c 7d 9h As 6s with either flop dealt first.
    let both = rows
        .iter()
        .find(|r| r.marked.iter().all(|m| m.counts.total() == TAILS))
        .unwrap();
    assert_eq!(both.probability, 2. / 9.);
    assert_eq!(
        both.residual,
        Counts {
            wins: 13_803_582,
            ties: 67_510,
            losses: 3_249_968
        }
    );
    Ok(())
}
