//! Six-handed preflop play with at most one raise, followed by a checkdown.
//! Prepare winner payouts once and reuse them across every sampled deal.
//! Folded cards still block the deck and folded chips still enter the pot.

use crate::table::{Game, Tree};

const SEATS: usize = 6;
const MASKS: usize = 1 << SEATS;
const MAX_NODES: usize = 2048;
type Net = [i64; SEATS];

/// An immutable betting tree with one payout row per possible winning set.
/// Side pots require the general [crate::table::Node::settle] path.
pub struct Opening {
    tree: Tree,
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
    game: &'a Opening,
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
    /// Requires six seats and at most one possible raise size. Use
    /// [Game::allow_limps] to include calls before that raise.
    pub fn new(game: &Game) -> Result<Self, &'static str> {
        if game.stacks.len() != SEATS
            || game.raises.len() > 1
            || game
                .raises
                .first()
                .is_some_and(|m| m.to.len() + usize::from(m.all_in) > 1)
        {
            return Err("Use six seats and at most one raise amount.");
        }
        let tree = Tree::new(game, MAX_NODES)?;
        if tree.root().actor().is_none() {
            return Err("Forced posts leave no decisions.");
        }
        let mut leaves = vec![None; tree.node_count()];
        let mut count = 0u32;
        for (i, slot) in leaves.iter_mut().enumerate() {
            let Some(pots) = tree.node(i).unwrap().pots() else {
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
            // At most 2,048 nodes times 63 possible winning subsets.
            count += (1 << eligible.count_ones()) - 1;
        }
        let mut nets = Vec::with_capacity(count as usize);
        for (i, &slot) in leaves.iter().enumerate() {
            let Some(leaf) = slot else { continue };
            let node = tree.node(i).unwrap();
            let mut subset = leaf.eligible;
            while subset != 0 {
                let ranks: [bool; SEATS] = std::array::from_fn(|s| subset & (1 << s) != 0);
                let paid = node.settle(&ranks)?;
                nets.push(std::array::from_fn(|s| paid.net[s]));
                subset = (subset - 1) & leaf.eligible;
            }
        }
        Ok(Self { tree, leaves, nets })
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// Heap buffers for payout lookup, excluding the tree and allocator.
    pub fn payout_bytes(&self) -> usize {
        self.leaves.capacity() * size_of::<Option<Leaf>>() + self.nets.capacity() * size_of::<Net>()
    }

    /// Higher ranks win. Only equality and ordering matter. Remove the
    /// lowest seat bit to reuse a smaller set's best rank and tied winners.
    pub fn showdown(&self, ranks: [u8; SEATS]) -> Showdown<'_> {
        let mut best = [0; MASKS];
        let mut winners = [0; MASKS];
        let mut slots = [0; MASKS];
        for mask in 1..MASKS {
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
