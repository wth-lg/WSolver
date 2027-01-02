//! Evaluate every offered action on the same hidden assignments.
//! Rebuild the prior at the selected point before sampling. All
//! remaining choices follow the fixed profile, including the hero's.

use super::{
    COMBOS, Deck, Draw, Policy,
    policy::{column, start, zeros},
    walk::Walk,
};
use crate::table::streets::Node;

pub struct Quote<'a> {
    pub(super) policy: &'a Policy,
    pub(super) deck: Deck<'a>,
    pub(super) pair: [usize; 2],
    pub(super) node: Node<'a>,
    pub(super) prior: Vec<Vec<f64>>,
}

/// One weighted observation. The hero's earlier weight is excluded
/// from all fields. Normalize after combining independent observations.
pub struct Prices {
    pub(super) mass: Vec<f64>,
    net: Vec<f64>,
}

impl Prices {
    pub fn mass(&self) -> &[f64] {
        &self.mass
    }
    /// Weighted net ticks from before the forced bets, one value
    /// per combination. The index follows the public action order.
    pub fn action(&self, index: usize) -> Option<&[f64]> {
        (index < self.net.len() / COMBOS).then(|| column(&self.net, index + 1))
    }
}

impl Policy {
    pub fn quote(&self, index: usize) -> Result<Quote<'_>, &'static str> {
        let tree = &self.board.tree;
        let node = tree
            .node(index)
            .ok_or("Choose a decision in the current tree.")?;
        let seat = node.actor().ok_or("This line has finished betting.")?;
        // Keep a live opponent in the pair. Prefer one who can still act.
        let opp = (0..node.committed().len())
            .filter(|&s| s != seat && node.live_mask() & (1 << s) != 0)
            .max_by_key(|&s| self.board.line.game.stacks[s] - node.committed()[s])
            .ok_or("This player has no live opponent.")?;
        let prior = self.reach(index)?;
        let deck = self.board.conditioned(&prior)?;
        Ok(Quote {
            policy: self,
            deck,
            pair: [seat, opp],
            node,
            prior,
        })
    }
}

impl<'a> Quote<'a> {
    pub fn pair(&self) -> [usize; 2] {
        self.pair
    }
    pub fn node(&self) -> Node<'a> {
        self.node
    }
    /// Multiply by this to include the actor's own history in a range
    /// estimate. The common public cards have already been removed.
    pub fn own(&self) -> &[f64] {
        &self.prior[self.pair[0]]
    }
    pub(super) fn buffers(&self) -> Result<(Prices, Vec<f64>), &'static str> {
        let k = self.node.choices().len();
        let prices = Prices {
            mass: zeros(COMBOS)?,
            net: zeros(k * COMBOS)?,
        };
        Ok((prices, zeros(self.policy.board.scratch_len())?))
    }
    /// A draw with no legal assignment contributes all zeros.
    /// Reserve proposal numbers outside the training interval.
    pub fn draw(&self, seed: u64, proposal: u64) -> Result<Prices, &'static str> {
        let (mut prices, mut work) = self.buffers()?;
        self.fill(seed, proposal, &mut prices, &mut work)?;
        Ok(prices)
    }
    pub(super) fn fill(
        &self,
        seed: u64,
        proposal: u64,
        prices: &mut Prices,
        work: &mut [f64],
    ) -> Result<(), &'static str> {
        let Some(draw) = self.deck.draw(self.pair, seed, proposal)? else {
            prices.mass.fill(0.);
            prices.net.fill(0.);
            return Ok(());
        };
        self.evaluate(&draw, prices, work);
        Ok(())
    }

    pub(super) fn evaluate(&self, draw: &Draw, prices: &mut Prices, work: &mut [f64]) {
        debug_assert_eq!(self.pair, draw.pair());
        prices.mass.fill(0.);
        let ranks = draw.ranks();
        let [seat, opp] = self.pair;
        let w = &self.prior[opp];
        ranks.sweep(w, false, |h, _, m| prices.mass[h] = m.total * draw.weight());
        let mut run = Walk {
            policy: self.policy,
            ranks: &ranks,
            seat,
            opp,
            delta: &mut [],
            visited: None,
        };
        for (j, (_, next)) in self.node.choices().enumerate() {
            let i = start(j + 1);
            run.visit(next, draw.weight(), w, &mut prices.net[i..i + COMBOS], work);
        }
    }
}
