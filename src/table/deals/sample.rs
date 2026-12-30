//! Seeded preflop chance for offline simulation. Each accepted deal has equal
//! weight. At a decision, expose only the acting seat's combo. Keep other hands
//! and the runout ranks hidden. Draw fresh batches and reserve disjoint proposal
//! intervals for evaluation. Never use this generator for dealing or security.

use super::{Cards, MAX_SEATS, Order, finish};
use crate::equity::multiway::sample::{Abort, Sampler as Draw};
use chop_solver::{cards::Card, equity::combo_index};
use rayon::{ThreadPool, prelude::*};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

/// Maximum attempts per call, including collisions.
pub const MAX_BATCH: usize = 65_536;
/// Exclusive proposal limit per seed. Each proposal reserves 256 random draws.
pub const STREAM_END: u64 = Draw::END;
/// Every physical pair exactly once with weight one.
pub const FULL_RANGE: &str = "22+,32+,42+,52+,62+,72+,82+,92+,T2+,J2+,Q2+,K2+,A2+";

fn index([a, b]: [Card; 2]) -> u16 {
    combo_index(a, b) as u16
}

/// One common runout with every seat's private cards removed, even for folds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    combos: [u16; MAX_SEATS],
    ranks: Order,
    seats: u8,
}

impl Sample {
    const EMPTY: Self = Self {
        combos: [0; MAX_SEATS],
        ranks: [0; MAX_SEATS],
        seats: 0,
    };

    pub(in crate::table) fn score(board: [Card; 5], hands: &[[Card; 2]]) -> Self {
        let mut combos = [0; MAX_SEATS];
        for (id, &hand) in combos.iter_mut().zip(hands) {
            *id = index(hand);
        }
        Self {
            combos,
            ranks: finish(board.into_iter().fold(Cards::default(), Cards::add), hands),
            seats: hands.len() as u8,
        }
    }

    /// All private cards still block the board and identify strategy rows.
    /// Only seats in the supplied mask have comparable ranks in this sample.
    pub(in crate::table) fn score_live(board: [Card; 5], hands: &[[Card; 2]], live: u16) -> Self {
        if live.count_ones() as usize == hands.len() {
            return Self::score(board, hands);
        }
        let mut combos = [0; MAX_SEATS];
        let mut kept = [[0; 2]; MAX_SEATS];
        let mut seats = [0usize; MAX_SEATS];
        let mut count = 0;
        for (seat, &hand) in hands.iter().enumerate() {
            combos[seat] = index(hand);
            if live & (1 << seat) != 0 {
                kept[count] = hand;
                seats[count] = seat;
                count += 1;
            }
        }
        let order = finish(
            board.into_iter().fold(Cards::default(), Cards::add),
            &kept[..count],
        );
        let mut ranks = [0; MAX_SEATS];
        for i in 0..count {
            ranks[seats[i]] = order[i];
        }
        Self {
            combos,
            ranks,
            seats: hands.len() as u8,
        }
    }

    /// Native combo indices in seat order.
    pub fn combos(&self) -> &[u16] {
        &self.combos[..self.seats as usize]
    }

    /// Pass to [crate::table::Node::settle]. Higher wins, equal ranks tie.
    pub fn ranks(&self) -> &[u8] {
        &self.ranks[..self.seats as usize]
    }
}

#[derive(Debug)]
pub struct Batch<'a> {
    /// Consumed interval, including rejected attempts.
    pub proposals: Range<u64>,
    pub collisions: usize,
    /// Accepted deals in proposal order. An empty slice gives no estimate.
    pub deals: &'a [Sample],
}

enum Source {
    Ranges(Draw),
    FullDeck(usize),
}

impl Source {
    fn sample(&self, seed: u64, proposal: u64) -> Result<Sample, Abort> {
        match self {
            Self::Ranges(source) => Ok(source
                .draw(seed, proposal, Sample::score)?
                .unwrap_or(Sample::EMPTY)),
            Self::FullDeck(seats) => {
                // Every board and set of disjoint seat pairs has the same
                // 5! × 2^seats orderings. Ignore the unused deck suffix.
                let deck = Draw::uniform::<{ 5 + 2 * MAX_SEATS }>(seed, proposal)
                    .map_err(|_| Abort::RetryLimit)?;
                let (board, rest) = deck.split_first_chunk::<5>().unwrap();
                let (hands, _) = rest.as_chunks::<2>();
                Ok(Sample::score(*board, &hands[..*seats]))
            }
        }
    }
}

/// A cursor over a seeded stream. Retains one reusable batch buffer.
pub struct Sampler {
    source: Source,
    ranges: Vec<Vec<(u16, f32)>>,
    seed: u64,
    next: u64,
    slots: Vec<Sample>,
}

impl Sampler {
    /// Deal from one shuffled deck with no rejected proposals. Only for
    /// unrestricted hands at every seat. Resume with this same constructor.
    pub fn uniform(seats: usize, seed: u64, start: u64) -> Result<Self, String> {
        if !(2..=MAX_SEATS).contains(&seats) {
            return Err(format!("Choose between 2 and {MAX_SEATS} seats."));
        }
        if start >= STREAM_END {
            return Err(format!("Start before proposal {STREAM_END}."));
        }
        let range = chop_solver::range::parse_range(FULL_RANGE, &[])?
            .into_iter()
            .map(|c| (index(c.cards), c.weight))
            .collect();
        Ok(Self {
            source: Source::FullDeck(seats),
            ranges: vec![range; seats],
            seed,
            next: start,
            slots: Vec::new(),
        })
    }

    /// Convert a full-deck stream to independent exact tickets per seat.
    /// Reject whole deals on collisions. Keep the original combo order.
    pub(in crate::table) fn reweight(
        &mut self,
        weight: impl Fn(usize, u16) -> f32,
    ) -> Result<(), String> {
        if !matches!(self.source, Source::FullDeck(_)) {
            return Err("Only full-deck streams can be reweighted.".into());
        }
        let mut ranges = self.ranges.clone();
        for (i, range) in ranges.iter_mut().enumerate() {
            for (id, w) in range {
                *w = weight(i, *id);
            }
        }
        self.source = Source::Ranges(Draw::weighted_preflop(&ranges)?);
        self.ranges = ranges;
        Ok(())
    }

    /// Start at zero or resume at a previous batch's exclusive end with the
    /// same seed and ranges. Supply 2–9 ranges of up to 16 KiB each.
    pub fn new(ranges: &[&str], seed: u64, start: u64) -> Result<Self, String> {
        if start >= STREAM_END {
            return Err(format!("Start before proposal {STREAM_END}."));
        }
        let (source, hands) = Draw::preflop(ranges)?;
        let ranges = hands
            .iter()
            .map(|seat| seat.iter().map(|c| (index(c.cards), c.weight)).collect())
            .collect();
        Ok(Self {
            source: Source::Ranges(source),
            ranges,
            seed,
            next: start,
            slots: Vec::new(),
        })
    }

    /// All positive (native combo index, input weight) pairs by seat, including
    /// hands that other seats may block. Weights are already used in sampling.
    pub fn ranges(&self) -> &[Vec<(u16, f32)>] {
        &self.ranges
    }

    /// Index of the next attempt, or [STREAM_END] when exhausted.
    pub fn position(&self) -> u64 {
        self.next
    }

    /// Consume 1 through [MAX_BATCH] proposals on a caller-owned private pool.
    /// Any overlap rejects the whole deal. Even an empty batch advances the
    /// cursor. Errors and cancellation (Ok(None)) leave it unchanged.
    pub fn next_batch(
        &mut self,
        count: usize,
        pool: &ThreadPool,
        cancel: &AtomicBool,
    ) -> Result<Option<Batch<'_>>, String> {
        if !(1..=MAX_BATCH).contains(&count) {
            return Err(format!("Choose between 1 and {MAX_BATCH} proposals."));
        }
        if pool.current_num_threads() > 64 {
            return Err("Use at most 64 workers.".into());
        }
        let start = self.next;
        let end = start
            .checked_add(count as u64)
            .filter(|&end| end <= STREAM_END)
            .ok_or_else(|| format!("This batch goes past the stream limit of {STREAM_END}."))?;
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        // Each proposal writes its own slot. Compact in order after all workers finish.
        self.slots
            .reserve_exact(count.saturating_sub(self.slots.len()));
        self.slots.resize(count, Sample::EMPTY);
        let result = pool.install(|| {
            self.slots
                .par_iter_mut()
                .enumerate()
                .try_for_each(|(i, slot)| {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(Abort::Cancelled);
                    }
                    *slot = self.source.sample(self.seed, start + i as u64)?;
                    Ok(())
                })
        });
        if let Err(reason) = result {
            return reason.result();
        }
        self.slots.retain(|s| s.seats != 0);
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.next = end;
        Ok(Some(Batch {
            proposals: start..end,
            collisions: count - self.slots.len(),
            deals: &self.slots,
        }))
    }
}

#[test]
fn splitting_at_a_proposal_preserves_the_accepted_sequence() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    let cancel = AtomicBool::new(false);
    let stream = || Sampler::new(&["AsAd,KhKc:0.5", "AsAh,TsTd:0.5"], 42, 0).unwrap();
    let mut one = stream();
    let all = one.next_batch(1000, &pool, &cancel).unwrap().unwrap();
    let mut split = stream();
    let first = split.next_batch(317, &pool, &cancel).unwrap().unwrap();
    assert!(first.collisions > 0);
    let (head, tail) = all.deals.split_at(first.deals.len());
    assert_eq!(first.deals, head);
    let rest = split.next_batch(683, &pool, &cancel).unwrap().unwrap();
    assert_eq!(rest.proposals, 317..1000);
    assert_eq!(rest.deals, tail);
}
