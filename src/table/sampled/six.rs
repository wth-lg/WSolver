//! Six-handed preflop play through one possible reraise, followed by a checkdown.
//! Prepare winner payouts once and reuse them across every sampled deal.
//! Folded cards still block the deck and folded chips still enter the pot.

mod challenge;
mod chart;
mod continuation;
mod drill;
mod evaluate;
pub mod flop;
mod reach;
mod reraise;
mod study;
mod train;
mod walk;
pub use crate::table::late::Rule;
pub use challenge::{Challenge, Gains};
pub use chart::{Chart, Sampling};
pub use continuation::{Continuation, TrainingDraws};
pub use drill::{Drill, Grade, Outcome};
pub use evaluate::{Evaluation, Reply, Response};
pub use reraise::{Situation, ThreeBet};
pub use study::Comparison;
pub use train::{EXAMPLE, TWO_SIZES};

use super::{Coverage, Options};
use crate::table::{Action, Game, Tree, heads_up::CLASSES};
use chop_solver::equity::COMBOS;
use std::{ops::Range, sync::Arc};

/// Convert a total in big blinds to ticks for the 100 bb six-seat lesson.
/// A big blind is two ticks. This is the amount to raise *to*, before
/// subtracting a blind or a previous call.
pub fn raise_to_ticks(text: &str) -> Result<u32, &'static str> {
    let error = "Enter 2 to 100 bb in steps of 0.5, for example 3.5.";
    let value = text.trim();
    let (integer, fraction) = match value.split_once('.') {
        Some((_, "")) => return Err(error),
        Some(pair) => pair,
        None => (value, ""),
    };
    if !integer.bytes().all(|b| b.is_ascii_digit()) {
        return Err(error);
    }
    let whole = integer
        .parse::<u32>()
        .ok()
        .filter(|x| (2..=100).contains(x))
        .ok_or(error)?;
    match fraction.trim_end_matches('0') {
        "" => Ok(2 * whole),
        "5" if whole < 100 => Ok(2 * whole + 1),
        _ => Err(error),
    }
}

/// A starting class from AA to 22 in the usual 13 by 13 order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Class {
    /// Counts over all suit combinations in this class, without permutations.
    pub coverage: Coverage,
    seen: u16,
    len: u8,
    mix: [f64; ACTIONS],
}
impl Class {
    /// Number of distinct physical combinations seen with positive opponent reach.
    pub fn trained_combos(&self) -> usize {
        self.seen.count_ones() as usize
    }

    /// In decision order. Uniform if counterfactual coverage is zero.
    pub fn strategy(&self) -> &[f64] {
        &self.mix[..self.len as usize]
    }
}

#[derive(Debug, PartialEq)]
pub struct Decision {
    pub node: usize,
    pub actor: usize,
    pub actions: Vec<Action>,
    /// One strategy per class. All 169 classes remain present.
    pub classes: Vec<Class>,
}

/// A sampled average strategy bound to its original betting tree.
/// This records no equilibrium or best-response guarantee.
pub struct Profile {
    opening: Arc<Opening>,
    options: Options,
    rule: Rule,
    decisions: Vec<Decision>,
    by_node: Vec<usize>,
    classes: [u8; COMBOS],
    bits: [u16; COMBOS],
}

impl Profile {
    pub fn tree(&self) -> &Tree {
        self.opening.tree()
    }
    pub fn options(&self) -> Options {
        self.options
    }
    pub fn rule(&self) -> Rule {
        self.rule
    }
    pub fn proposals(&self) -> Range<u64> {
        let o = self.options;
        o.start..o.start + u64::from(o.batches) * o.batch_size as u64
    }
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }
    /// An out-of-range index or a terminal has no decision.
    pub fn decision(&self, node: usize) -> Option<&Decision> {
        self.decisions.get(*self.by_node.get(node)?)
    }
    /// Was this combination dealt with positive opponent reach at least once?
    /// This says nothing about how often it was dealt or the accuracy of its price.
    pub fn observed(&self, node: usize, combo: u16) -> Option<bool> {
        let h = self.hand(node, combo)?;
        Some(h.seen & self.bits[combo as usize] != 0)
    }
    /// Map a native combo index to its shared policy at this node.
    pub fn hand(&self, node: usize, combo: u16) -> Option<&Class> {
        self.decision(node)?
            .classes
            .get(*self.classes.get(combo as usize)? as usize)
    }
}

const SEATS: usize = 6;
const MASKS: usize = 1 << SEATS;
const SIZES: usize = 2;
const ACTIONS: usize = SIZES + 2; // Fold and call, or check.
// Two opening totals × two reraise totals, with calls after the open.
// The tree builder stops here before allocating any payout rows.
const MAX_NODES: usize = 4_832;
type Net = [i64; SEATS];

/// An immutable betting tree with one payout row per possible winning set.
/// Side pots require the general [crate::table::Node::settle] path.
pub struct Opening {
    game: Game,
    tree: Tree,
    payouts: Payouts,
}

struct Payouts {
    eligible: usize,
    leaves: Vec<Option<Leaf>>,
    nets: Vec<Net>,
}

#[derive(Clone, Copy)]
struct Leaf {
    eligible: u8,
    offset: u32,
}

/// One ranking applied to all terminal nodes of an [Opening].
pub struct Showdown<'a> {
    game: &'a Payouts,
    slots: [u8; MASKS],
}

// Each pot needs only the nonempty subsets of its eligible seats.
// Store these in descending mask order, including every possible split.
const SLOT: [[u8; MASKS]; MASKS] = {
    let mut table = [[0; MASKS]; MASKS];
    let mut mask = 1;
    while mask < MASKS {
        let mut subset = mask;
        let mut offset = 0;
        while subset != 0 {
            table[mask][subset] = offset;
            subset = (subset - 1) & mask;
            offset += 1;
        }
        mask += 1;
    }
    table
};

impl Opening {
    /// Six players may open and reraise, with up to two totals per menu.
    /// The general [Tree] enforces bet sizes and reopening. Use
    /// [Game::allow_limps] for calls before the open. A full game with
    /// both limps and reraises exceeds this trainer's 4,832-node limit.
    pub fn new(game: &Game) -> Result<Self, &'static str> {
        if game.stacks.len() != SEATS
            || game.raises.len() > 2
            || game
                .raises
                .iter()
                .any(|m| m.to.len() + usize::from(m.all_in) > SIZES)
        {
            return Err("Use six seats, at most one reraise and up to two totals per menu.");
        }
        let tree = Tree::new(game, MAX_NODES)?;
        if tree.root().actor().is_none() {
            return Err("Forced posts leave no decisions.");
        }
        let payouts = Payouts::prepare(
            tree.node_count(),
            |i| tree.node(i).unwrap().pots(),
            |i, ranks| tree.node(i).unwrap().settle(ranks),
        )?;
        Ok(Self {
            game: game.clone(),
            tree,
            payouts,
        })
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// Heap buffers for payout lookup, excluding the tree and allocator.
    pub fn payout_bytes(&self) -> usize {
        self.payouts.bytes()
    }

    /// Higher ranks win. Only equality and ordering matter.
    pub fn showdown(&self, ranks: [u8; SEATS]) -> Showdown<'_> {
        self.payouts.showdown(ranks)
    }
}

impl Payouts {
    fn prepare(
        nodes: usize,
        pots: impl Fn(usize) -> Option<crate::table::Pots>,
        settle: impl Fn(usize, &[bool; SEATS]) -> Result<crate::table::Settlement, &'static str>,
    ) -> Result<Self, &'static str> {
        debug_assert!(nodes <= MAX_NODES);
        let mut leaves = vec![None; nodes];
        let mut count = 0u32;
        for (i, slot) in leaves.iter_mut().enumerate() {
            let Some(pots) = pots(i) else {
                continue;
            };
            let [pot] = pots.layers() else {
                return Err("Use the general trainer for games with side pots.");
            };
            let eligible = pot.eligible as u8;
            *slot = Some(Leaf {
                eligible,
                offset: count,
            });
            // At most 4,832 nodes times 63 possible winning subsets.
            count += (1 << eligible.count_ones()) - 1;
        }
        let mut nets = Vec::with_capacity(count as usize);
        for (i, &slot) in leaves.iter().enumerate() {
            let Some(leaf) = slot else { continue };
            let mut subset = leaf.eligible;
            while subset != 0 {
                let ranks: [bool; SEATS] = std::array::from_fn(|s| subset & (1 << s) != 0);
                let paid = settle(i, &ranks)?;
                nets.push(std::array::from_fn(|s| paid.net[s]));
                subset = (subset - 1) & leaf.eligible;
            }
        }
        let eligible = leaves
            .iter()
            .flatten()
            .fold(0, |all, leaf| all | leaf.eligible as usize);
        Ok(Self {
            eligible,
            leaves,
            nets,
        })
    }

    fn bytes(&self) -> usize {
        self.leaves.capacity() * size_of::<Option<Leaf>>() + self.nets.capacity() * size_of::<Net>()
    }

    /// Higher ranks win. Only equality and ordering matter. Remove the
    /// lowest seat bit to reuse a smaller set's best rank and tied winners.
    fn showdown(&self, ranks: [u8; SEATS]) -> Showdown<'_> {
        let mut best = [0; MASKS];
        let mut winners = [0; MASKS];
        let mut slots = [0; MASKS];
        let mut score = |mask: usize| {
            let bit = mask & mask.wrapping_neg();
            let prior = mask ^ bit;
            let rank = ranks[bit.trailing_zeros() as usize];
            let high = best[prior];
            best[mask] = high.max(rank);
            winners[mask] = match rank.cmp(&high) {
                std::cmp::Ordering::Greater => bit as u8,
                std::cmp::Ordering::Equal => winners[prior] | bit as u8,
                std::cmp::Ordering::Less => winners[prior],
            };
            slots[mask] = SLOT[mask][winners[mask] as usize];
        };
        if self.eligible == MASKS - 1 {
            (1..MASKS).for_each(score);
        } else {
            // Visit only subsets of seats still eligible for at least one pot.
            // Increasing mask order keeps the smaller lookup ready for ties.
            let mut mask = 0usize;
            while mask != self.eligible {
                mask = mask.wrapping_sub(self.eligible) & self.eligible;
                score(mask);
            }
        }
        Showdown { game: self, slots }
    }
}
impl Showdown<'_> {
    /// Whole ticks won or lost relative to each seat's original stack.
    /// Returns `None` for invalid indices and decisions that remain open.
    pub fn net(&self, node: usize) -> Option<[i64; SEATS]> {
        let leaf = self.game.leaves.get(node).copied().flatten()?;
        Some(self.game.nets[leaf.offset as usize + self.slots[leaf.eligible as usize] as usize])
    }
}
