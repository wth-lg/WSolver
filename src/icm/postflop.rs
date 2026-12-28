//! Regular tournament prizes at a heads-up postflop decision.
//!
//! Use integer chip ticks for the whole ledger. OOP and IP occupy seats 0
//! and 1. Other seats have no cards or further action. They keep the chips
//! left after funding the pot, but their prize equity can still change.
//! This is equal-skill ICM without bounties. Price each settlement before
//! averaging across hands and runouts. For repeated lookups use [Table::cache].
//!
//! ```
//! use wsolver::icm::postflop::Table;
//! // IP bets the 20-tick pot after OOP checks.
//! let table = Table::new(&[40, 40, 20], &[10, 10, 0], &[60., 40.])?;
//! let fold = table.price([0, 20])?;
//! let win = table.price([40, -20])?;
//! let loss = table.price([-20, 40])?;
//! let call = 0.4 * win[0].after + 0.6 * loss[0].after;
//! // Calling gains 4 chips over folding but costs about 2.36 prize units.
//! assert!((call - fold[0].after + 106. / 45.).abs() < 1e-12);
//! # Ok::<(), String>(())
//! ```

mod cache;
pub mod holdem;

use super::{Player, Tournament};
pub use cache::{Cache, Cost, Limits};

/// One seat in input order. Only `stack` is measured in chip ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// Chips left after settlement, including any refund.
    pub stack: u32,
    /// Expected prize before anyone funded the pot.
    pub before: f64,
    /// Expected prize after settlement. A busted seat takes last place.
    pub after: f64,
    /// Signed change from before the hand. This excludes the guaranteed
    /// floor before subtracting and can retain more precision than after − before.
    pub change: f64,
}

/// A fixed pot ledger and its exact Malmuth-Harville baseline.
#[derive(Debug)]
pub struct Table {
    pot: u32,
    behind: Vec<u32>,
    prior: Tournament,
}

impl Table {
    /// Supply 2–10 pre-hand stacks and a contribution for every seat,
    /// including explicit zeros. Every seat must retain at least one tick.
    /// The pot plus both active stacks behind must fit in u32.
    ///
    /// List prizes highest first, one per place, omitting trailing zeros
    /// if desired. Each prize must be zero or in 1e-280..=1e300.
    pub fn new(stacks: &[u32], paid: &[u32], payouts: &[f64]) -> Result<Self, String> {
        let n = stacks.len();
        if !(2..=10).contains(&n) || paid.len() != n {
            return Err("Supply 2–10 stacks and one pot contribution per seat.".into());
        }
        if !(1..=n).contains(&payouts.len())
            || payouts
                .iter()
                .any(|&p| p != 0. && !(1e-280..=1e300).contains(&p))
        {
            return Err("Supply up to one prize per seat, each zero or in 1e-280..=1e300.".into());
        }
        if stacks.iter().zip(paid).any(|(s, p)| p >= s) {
            return Err("Every seat must have chips left after funding the pot.".into());
        }
        let behind: Vec<_> = stacks.iter().zip(paid).map(|(s, p)| s - p).collect();
        let overflow = "Pot plus both active stacks behind must fit in u32 ticks.";
        let pot = paid
            .iter()
            .copied()
            .try_fold(0, u32::checked_add)
            .ok_or(overflow)?;
        if pot == 0 {
            return Err("Contributions must fund a positive pot.".into());
        }
        pot.checked_add(behind[0])
            .and_then(|v| v.checked_add(behind[1]))
            .ok_or(overflow)?;
        let initial: Vec<_> = stacks.iter().copied().map(f64::from).collect();
        let prior = super::calculate(&initial, payouts)?;
        Ok(Self { pot, behind, prior })
    }

    /// All seats in the pre-hand field, including their finish probabilities.
    pub fn baseline(&self) -> &[Player] {
        self.prior.players()
    }

    /// Apply [crate::pot_limit::Node::net] to the chips behind at the spot,
    /// in OOP, IP order. Net ticks include the original pot. This checks
    /// conservation and effective stacks, leaving action legality to the tree.
    pub fn price(&self, net: [i64; 2]) -> Result<Vec<Seat>, String> {
        if net[0].checked_add(net[1]) != Some(i64::from(self.pot)) {
            return Err("Net chips must sum to the pot at the start of the spot.".into());
        }
        let effective = self.behind[0].min(self.behind[1]);
        if net.iter().any(|&x| x < -i64::from(effective)) {
            return Err("A loss cannot exceed the smaller active stack behind.".into());
        }
        let mut stacks = self.behind.clone();
        for (stack, delta) in stacks.iter_mut().zip(net) {
            // Conservation and the effective stack bound limit the gain to pot + effective.
            *stack =
                u32::try_from(i64::from(*stack) + delta).map_err(|_| "Invalid final stack.")?;
        }
        let prizes = &self.prior.payouts;
        let floor = prizes[prizes.len() - 1];
        let chips: Vec<_> = stacks.iter().copied().map(f64::from).collect();
        let after = super::evaluate(&chips, prizes)?;
        let total: f64 = chips.iter().sum();
        let mut seats = Vec::with_capacity(stacks.len());
        for ((stack, old), new) in stacks.into_iter().zip(self.baseline()).zip(after) {
            let change = if prizes[0] == floor {
                0.
            } else if prizes[1] == floor {
                // A single premium is linear, including both finalists.
                (new.stack - old.stack) * ((prizes[0] - floor) / total)
            } else {
                new.finish
                    .iter()
                    .zip(&old.finish)
                    .zip(prizes)
                    .map(|((p, q), prize)| (p - q) * (prize - floor))
                    .sum()
            };
            seats.push(Seat {
                stack,
                before: old.expected_prize,
                after: new.expected_prize,
                change,
            });
        }
        Ok(seats)
    }
}
