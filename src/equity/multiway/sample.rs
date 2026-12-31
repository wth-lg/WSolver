//! Seeded Monte Carlo estimates for ranges too broad to enumerate.
//! For offline analysis only. Never use this generator for dealing or security.

mod draw;

use super::{Player, SEATS, Table, rank::winners};
use chop_solver::cards::Card;
pub(crate) use draw::{Sampler, Stream};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Separate ceiling for each of the two budgets in [`Options`].
pub const MAX_PROPOSALS: usize = 20_000_000;
const BATCH: usize = 1024;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub seed: u64,
    /// Desired number of accepted deals.
    pub samples: usize,
    /// Limit on all attempts, including collisions.
    pub max_proposals: usize,
    /// Private pool size, from 1 to 64.
    pub threads: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            seed: 42,
            samples: 100_000,
            max_proposals: 5_000_000,
            threads: 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Reached the requested number of compatible deals.
    Samples,
    /// Exhausted the attempts before reaching the requested sample count.
    ProposalLimit,
}

#[derive(Debug, PartialEq)]
pub struct Report {
    pub board: Vec<Card>,
    /// In input order. Use [`Player::equity`] for each seat’s share of the pot.
    pub players: Vec<Player>,
    pub seed: u64,
    pub requested: usize,
    pub max_proposals: usize,
    pub accepted: usize,
    pub collisions: usize,
    pub stopped: Stop,
}

impl Report {
    pub fn proposals(&self) -> usize {
        self.accepted + self.collisions
    }

    /// Two-sided 95% Hoeffding radius for any one seat’s equity, in pot
    /// fractions. Clip the interval to [0, 1]. Coverage is per seat, not
    /// simultaneous. Under independent draws, even conditional on the
    /// acceptance pattern, each accepted share is independent in [0, 1].
    /// Thus 2 exp(-2 n r²) = 0.05 gives a bound even with zero observed variance.
    pub fn margin_95(&self) -> f64 {
        (40_f64.ln() / (2. * self.accepted as f64)).sqrt().min(1.)
    }
}

pub(crate) enum Abort {
    Cancelled,
    RetryLimit,
}

impl Abort {
    pub(crate) fn result<T>(self) -> Result<Option<T>, String> {
        match self {
            Self::Cancelled => Ok(None),
            Self::RetryLimit => Err("Random draw limit reached. Choose another seed.".into()),
        }
    }
}

// 2520 is the least common multiple of 1 through 9. Integer split units
// make reductions exact regardless of Rayon's partition or merge order.
const POT: u64 = 2520;

#[derive(Default)]
struct Counts {
    accepted: usize,
    proposals: usize,
    wins: [usize; SEATS],
    ties: [usize; SEATS],
    shares: [u64; SEATS],
}

impl Counts {
    fn record(&mut self, mut winners: u16) {
        self.proposals += 1;
        if winners == 0 {
            return;
        }
        self.accepted += 1;
        let n = winners.count_ones();
        while winners != 0 {
            let i = winners.trailing_zeros() as usize;
            if n == 1 {
                self.wins[i] += 1;
            } else {
                self.ties[i] += 1;
                self.shares[i] += POT / u64::from(n);
            }
            winners &= winners - 1;
        }
    }

    fn merge(mut self, other: Self) -> Self {
        self.accepted += other.accepted;
        self.proposals += other.proposals;
        for i in 0..SEATS {
            self.wins[i] += other.wins[i];
            self.ties[i] += other.ties[i];
            self.shares[i] += other.shares[i];
        }
        self
    }

    fn player(&self, i: usize) -> Player {
        let n = self.accepted as f64;
        Player {
            win: self.wins[i] as f64 / n,
            tie: self.ties[i] as f64 / n,
            loss: (self.accepted - self.wins[i] - self.ties[i]) as f64 / n,
            tie_share: self.shares[i] as f64 / (POT as f64 * n),
        }
    }
}

/// Sample the same weighted shared-pot game as [`super::calculate`]. Draw all
/// seats independently and discard any overlapping assignment. Complete each
/// accepted board uniformly without replacement. Both budgets must be in
/// the range 1 through [`MAX_PROPOSALS`]. A short run reports [`Stop::ProposalLimit`].
/// No accepted deals is an error. Cancellation discards results with Ok(None).
pub fn calculate(
    board: &str,
    ranges: &[&str],
    options: Options,
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    let Options {
        seed,
        samples,
        max_proposals,
        threads,
    } = options;
    if !(1..=MAX_PROPOSALS).contains(&samples) || !(1..=MAX_PROPOSALS).contains(&max_proposals) {
        return Err(format!(
            "Choose sample and proposal counts between 1 and {MAX_PROPOSALS}."
        ));
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let table = Table::parse(board, ranges)?;
    let sampler = draw::Sampler::new(&table, ranges)?;
    let pool = crate::pool(threads, &mut None)?;
    let mut total = Counts::default();
    while total.accepted < samples && total.proposals < max_proposals {
        // Even if every proposal succeeds, a parallel wave cannot overshoot.
        // Finish a short tail in one job to avoid repeated tiny pool calls.
        let needed = samples - total.accepted;
        let (end, step) = if needed <= BATCH {
            (max_proposals, max_proposals)
        } else {
            (max_proposals.min(total.proposals + needed), BATCH)
        };
        let wave = pool.install(|| {
            (total.proposals..end)
                .into_par_iter()
                .step_by(step)
                .map(|start| {
                    let mut part = Counts::default();
                    for i in start..end.min(start + step) {
                        if cancel.load(Ordering::Relaxed) {
                            return Err(Abort::Cancelled);
                        }
                        part.record(sampler.draw(seed, i as u64, winners)?.unwrap_or(0));
                        if part.accepted == needed {
                            break;
                        }
                    }
                    Ok(part)
                })
                .try_reduce(Counts::default, |a, b| Ok(a.merge(b)))
        });
        match wave {
            Ok(part) => total = total.merge(part),
            Err(reason) => return reason.result(),
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let accepted = total.accepted;
    if accepted == 0 {
        return Err(format!(
            "No compatible hands in {max_proposals} attempts. Check for shared cards or widen the ranges."
        ));
    }
    Ok(Some(Report {
        board: table.board,
        players: (0..ranges.len()).map(|i| total.player(i)).collect(),
        seed,
        requested: samples,
        max_proposals,
        accepted,
        collisions: total.proposals - accepted,
        stopped: if accepted == samples {
            Stop::Samples
        } else {
            Stop::ProposalLimit
        },
    }))
}
