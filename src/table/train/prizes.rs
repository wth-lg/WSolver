//! Exact tournament prizes for settled pots. [TournamentField] can include
//! frozen stacks outside the hand. Survivors play for the top prizes under
//! ICM. Simultaneous busts share places only for equal starting stacks.

mod field;
pub use field::{FieldSettlement, TournamentField};

const MAX_FIELD: usize = 10;

use super::{Report, Table, Tree};
use crate::{
    icm,
    table::{Node, Settlement},
};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug)]
pub struct PrizeOptions {
    /// Private workers, 1 to 16.
    pub threads: usize,
    /// 1 to 100,000 simultaneous sweeps.
    pub max_iterations: u32,
    /// Optional mean unilateral gain target in payout units, checked every
    /// 32 sweeps and at the cap. No equilibrium guarantee for multiplayer.
    pub target_prize: Option<f64>,
    /// Additional training storage, 1 to 256 MiB.
    pub max_memory_mb: usize,
}

impl Default for PrizeOptions {
    fn default() -> Self {
        let o = super::Options::default();
        Self {
            threads: o.threads,
            max_iterations: o.max_iterations,
            target_prize: None,
            max_memory_mb: o.max_memory_mb,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct PrizeReport {
    /// Expected prize per seat before posting.
    pub baseline: Vec<f64>,
    /// Seat and hand EVs are changes from baseline in payout units.
    /// Best response EVs are also changes. Gains are improvements over play.
    pub changes: Report,
}

/// Train with [settle_prizes] utilities on the exact preflop deals. Supply
/// nonincreasing payouts, highest first, omitting trailing zeros if desired.
/// Only the players at this table are modeled. No bounties or future betting.
/// The largest supported prize is 1e300. Each terminal/order pair adds
/// seats × 2^seats to the shared 500 million work-unit budget.
/// Cancellation returns `Ok(None)`. Betting ends preflop as in [super::solve].
pub fn solve_prizes(
    tree: &Tree,
    table: &Table,
    payouts: &[f64],
    options: PrizeOptions,
    cancel: &AtomicBool,
) -> Result<Option<PrizeReport>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let prices = Prizes::new(&tree.stacks, payouts)?;
    let limits = super::Limits {
        threads: options.threads,
        max_iterations: options.max_iterations,
        target: options.target_prize,
        max_memory_mb: options.max_memory_mb,
    };
    let result = super::run(tree, table, limits, Some(&prices), cancel)?;
    Ok(result.map(|changes| PrizeReport {
        baseline: prices.baseline(),
        changes,
    }))
}

/// Gross expected prizes in seat order after one terminal showdown or fold.
/// As for [Node::settle], pass one strength per seat, higher wins.
/// Survivors play for the top places under ICM. Of those eliminated, larger
/// stacks before posting place higher. Equal starting stacks split the
/// corresponding prizes evenly.
pub fn settle_prizes<T: Ord>(
    node: Node<'_>,
    strengths: &[T],
    payouts: &[f64],
) -> Result<Vec<f64>, String> {
    let paid = node.settle(strengths)?;
    let prices = Prizes::new(&node.tree.stacks, payouts)?;
    let after = prices.after(&paid.net[..node.tree.seats])?;
    Ok(after[..node.tree.seats]
        .iter()
        .map(|v| v + prices.floor)
        .collect())
}

#[derive(Debug)]
pub(super) struct Prizes {
    pub(super) stacks: Vec<u32>,
    floor: f64,
    payouts: Vec<f64>,
    before: Vec<f64>,
}

impl Prizes {
    pub(super) fn new(stacks: &[u32], payouts: &[f64]) -> Result<Self, String> {
        let chips: Vec<_> = stacks.iter().copied().map(f64::from).collect();
        let field = icm::calculate(&chips, payouts)?;
        // Leave room for up to C(48,5) board weights or 100,000 regret updates.
        if payouts[0] > 1e300 {
            return Err("rescale payouts to at most 1e300 per place".into());
        }
        let mut payouts = payouts.to_vec();
        payouts.resize(stacks.len(), 0.);
        let floor = payouts[stacks.len() - 1];
        // Keep the guaranteed last prize out of both sides of each subtraction.
        for p in &mut payouts {
            *p -= floor;
        }
        let before = field
            .players()
            .iter()
            .map(|player| {
                player
                    .finish
                    .iter()
                    .zip(&payouts)
                    .map(|(p, prize)| p * prize)
                    .sum()
            })
            .collect();
        Ok(Self {
            stacks: stacks.to_vec(),
            floor,
            payouts,
            before,
        })
    }

    pub(super) fn for_streets(stacks: &[u32], payouts: &[f64]) -> Result<Self, String> {
        let prices = Self::new(stacks, payouts)?;
        let chips: f64 = stacks.iter().copied().map(f64::from).sum();
        if prices.spread() > 0. && prices.spread() / chips < f64::MIN_POSITIVE {
            return Err("Rescale payouts so the prize spread per chip is a normal number.".into());
        }
        Ok(prices)
    }

    pub(super) fn spread(&self) -> f64 {
        self.payouts[0]
    }

    pub(super) fn baseline(&self) -> Vec<f64> {
        self.before.iter().map(|v| v + self.floor).collect()
    }

    // If only first pays above the guaranteed floor, ICM is exactly linear.
    // Price net ticks directly to retain small changes on very deep stacks.
    pub(super) fn per_tick(&self, tree: &Tree) -> Option<f64> {
        debug_assert_eq!(self.stacks, tree.stacks);
        self.rate()
    }

    pub(super) fn rate(&self) -> Option<f64> {
        (self.payouts[1] == 0.).then(|| {
            let chips: f64 = self.stacks.iter().copied().map(f64::from).sum();
            self.payouts[0] / chips
        })
    }

    fn after(&self, net: &[i64]) -> Result<[f64; MAX_FIELD], String> {
        let stacks = &self.stacks;
        let mut result = [0.; MAX_FIELD];
        let mut live = Vec::with_capacity(stacks.len());
        let mut seats = Vec::with_capacity(stacks.len());
        let mut out = Vec::with_capacity(stacks.len());
        for (i, &stack) in stacks.iter().enumerate() {
            // Only the dealt prefix has a chip settlement.
            let chips = i64::from(stack) + net.get(i).copied().unwrap_or(0);
            if chips == 0 {
                out.push(i);
            } else {
                live.push(chips as f64);
                seats.push(i);
            }
        }
        let n = live.len();
        if n == 1 {
            result[seats[0]] = self.payouts[0];
        } else {
            let field = icm::calculate(&live, &self.payouts[..n])?;
            for (i, p) in seats.into_iter().zip(field.players()) {
                result[i] = p.expected_prize;
            }
        }

        out.sort_unstable_by_key(|&i| std::cmp::Reverse(stacks[i]));
        let mut place = n;
        for group in out.chunk_by(|&i, &j| stacks[i] == stacks[j]) {
            let prizes = &self.payouts[place..place + group.len()];
            let share = prizes.iter().sum::<f64>() / group.len() as f64;
            for &i in group {
                result[i] = share;
            }
            place += group.len();
        }
        Ok(result)
    }

    pub(super) fn changes(&self, net: &[i64]) -> Result<[f64; MAX_FIELD], String> {
        let mut after = self.after(net)?;
        for (v, before) in after.iter_mut().zip(&self.before) {
            *v -= before;
        }
        Ok(after)
    }

    pub(super) fn accumulate(
        &self,
        tree: &Tree,
        paid: &Settlement,
        boards: u32,
        sums: &mut [f64],
    ) -> Result<(), String> {
        let changes = self.changes(&paid.net[..tree.seats])?;
        for (sum, v) in sums.iter_mut().zip(changes) {
            *sum += v * f64::from(boards);
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn equal_stacks_split_their_places_above_a_shorter_bust() -> Result<(), String> {
    use crate::table::{Action::*, Game, Menu};
    let tree = Tree::new(
        &Game {
            stacks: vec![14, 10, 10, 6],
            button: 1,
            small_blind: 1,
            big_blind: 2,
            ante: 1,
            raises: vec![Menu {
                to: vec![],
                all_in: true,
            }],
            allow_limps: false,
        },
        64,
    )?;
    let leaf = tree.replay(&[(0, RaiseTo(13)), (1, Call), (2, Call), (3, Call)])?;
    // The shortest stack has the second-best hand but still finishes last.
    let prizes = settle_prizes(leaf, &[4, 1, 2, 3], &[60., 30., 10.])?;
    assert_eq!(prizes, [60., 20., 20., 0.]);
    Ok(())
}
