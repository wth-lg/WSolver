use super::super::{Payouts, SEATS, Showdown};
use super::Flop;
use crate::table::{
    Menu,
    streets::{Postflop, Street, Tree},
};

// Six players with two possible bets and no raise need 763 public nodes.
// A raise in a full six-player pot can take this over 10,000 nodes.
pub(super) const MAX_NODES: usize = 1024;

/// Betting on this public board. Every called hand runs out to showdown.
/// No later betting rounds enter this study.
pub struct Plan {
    start: Flop,
    tree: Tree,
    pub(super) menus: Postflop,
    pub(super) payouts: Payouts,
}

impl Flop {
    /// One or two bets and up to two raise totals in ticks. Totals start
    /// from zero on this street. Include the entire remaining stack for a shove.
    /// Each raise must be legal against every bet short of a shove.
    pub fn plan(&self, bets: &[u32], raises: &[u32]) -> Result<Plan, &'static str> {
        let cap = self.remaining()[self.first()];
        let valid = |row: &[u32], min: u32| {
            (matches!(row,[a,b] if a<b) || row.len() == 1)
                && row.iter().all(|&x| x == cap || (min..cap).contains(&x))
        };
        if !valid(bets, self.game.big_blind) {
            return Err("Choose one or two increasing bets from one big blind up to all-in.");
        }
        let menu = |row: &[u32]| Menu {
            to: row.into(),
            all_in: false,
        };
        let mut levels = vec![menu(bets)];
        if !raises.is_empty() {
            let &high = bets
                .iter()
                .rev()
                .find(|&&x| x < cap)
                .ok_or("No one can raise an all-in.")?;
            if !valid(raises, high.saturating_mul(2)) {
                return Err(
                    "Use one or two increasing raises to at least twice the largest non-all-in bet or all-in.",
                );
            }
            levels.push(menu(raises));
        }
        let mut post = self
            .previous
            .as_ref()
            .map(|h| h.menus.clone())
            .unwrap_or_default();
        match self.street() {
            Street::Flop => post.flop = levels,
            Street::Turn => post.turn = levels,
            Street::River => post.river = levels,
            Street::Preflop => unreachable!(),
        }
        let tree = Tree::at_street(&self.game, &post, &self.line, self.street(), MAX_NODES)?;
        let payouts = Payouts::prepare(
            tree.node_count(),
            |i| tree.node(i).unwrap().pots(),
            |i, ranks| tree.node(i).unwrap().settle(ranks),
        )?;
        Ok(Plan {
            start: self.clone(),
            tree,
            menus: post,
            payouts,
        })
    }
}

impl Plan {
    pub fn start(&self) -> &Flop {
        &self.start
    }
    /// Betting choices from the flop through the current board. A street
    /// keeps its complete menu even when all players checked.
    pub fn menus(&self) -> &Postflop {
        &self.menus
    }
    pub fn tree(&self) -> &Tree {
        &self.tree
    }
    pub fn payout_bytes(&self) -> usize {
        self.payouts.bytes()
    }

    /// Higher ranks win. Net amounts include the preflop contributions.
    pub fn showdown(&self, ranks: [u8; SEATS]) -> Showdown<'_> {
        self.payouts.showdown(ranks)
    }
}
