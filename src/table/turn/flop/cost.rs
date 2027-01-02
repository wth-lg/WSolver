use super::*;
use crate::table::{
    streets::{Sizes, Start, Street, Tree},
    turn::{Chips, plan::Layout, runouts::Entry, sweep::buffers},
};

/// In all three modes, prices and the final strategy use f64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precision {
    /// Keep all arrays in f64.
    Double,
    /// Round the two cumulative tables on write.
    Compact,
    /// Also store the current turn and river strategies in f32.
    Small,
}

impl Precision {
    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Compact => "Compact",
            Self::Double => "Double",
        }
    }

    pub fn history(compact: bool) -> Self {
        if compact { Self::Compact } else { Self::Double }
    }
}

/// Planned numeric payload. Excludes public tree metadata, private
/// hand lists, temporary range preparation and allocator overhead.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub nodes: usize,
    pub turns: usize,
    pub complete: bool,
    pub hands: [usize; 2],
    pub opening: usize,
    pub cells: usize,
    pub matrices: usize,
    /// Shared five-card indices replace all dense matchup matrices.
    pub indexed: bool,
    direct: usize,
    shared: usize,
    scratch: usize,
    pub folds: usize,
    pub ranks: usize,
    pub traversal: usize,
    pub strategies: usize,
}

impl Budget {
    pub(super) fn select_index(&mut self, indexed: bool) {
        if indexed == self.indexed || self.shared == 0 {
            return;
        }
        self.indexed = indexed;
        if indexed {
            self.matrices = self.shared;
            self.traversal += self.scratch;
        } else {
            self.matrices = self.direct;
            self.traversal -= self.scratch;
        }
    }

    /// Number of bytes for the same game using an index when available,
    /// or direct matchup matrices. Precision is unchanged.
    pub fn storage_bytes(self, indexed: bool, compact: bool) -> usize {
        self.storage_in(indexed, Precision::history(compact))
    }
    pub fn storage_in(mut self, indexed: bool, precision: Precision) -> usize {
        self.select_index(indexed);
        self.training_bytes(precision)
    }

    /// Store just regret and cumulative reach-weighted strategy in
    /// 32-bit cells. Use build_compact and train_compact with this limit.
    pub fn compact_bytes(&self) -> usize {
        self.bytes()
            .saturating_sub(2 * self.cells * size_of::<f32>())
    }
    pub(super) fn required(&self, compact: bool) -> usize {
        self.training_bytes(Precision::history(compact))
    }

    pub fn training_bytes(&self, precision: Precision) -> usize {
        match precision {
            Precision::Double => self.bytes(),
            Precision::Compact => self.compact_bytes(),
            // Two f32 arrays reuse the final f64 buffer. The sum gets
            // its own f32 array. Live flop rows stay in a separate f64
            // buffer. Checkpoints already include the largest branch.
            Precision::Small => {
                self.compact_bytes() - self.cells * size_of::<f32>()
                    + self.opening * size_of::<f64>()
            }
        }
    }
    pub fn bytes(&self) -> usize {
        self.matrices + self.folds + self.ranks + self.traversal + self.strategies
    }
}

pub(super) fn tree(chips: Chips, sizes: &Sizes) -> Result<Tree, &'static str> {
    let start = Start {
        street: Street::Flop,
        button: 1,
        pot: chips.pot,
        stacks: chips.left.to_vec(),
        min_bet: chips.blind,
    };
    let tree = Tree::with_sizes(start, sizes, 4096)?;
    if tree.root().street() != Street::Flop
        || tree.root().actor().is_none()
        || tree.root().choices().len() < 2
    {
        return Err("Give the first player a flop bet to study.");
    }
    Ok(tree)
}

impl Deal {
    /// Count complete three-street layouts before building the large
    /// river matrices or training buffers. Retain just one turn at a time.
    pub fn budget(
        &self,
        chips: Chips,
        sizes: &Sizes,
        turns: &[Card],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Budget>, &'static str> {
        let tree = tree(chips, sizes)?;
        let nodes = tree.node_count();
        let mut b = Budget {
            nodes,
            ..Budget::default()
        };
        let mut largest = 0;
        let mut width = [0usize; 2];
        let Some(cards) = self.collect_turns(turns, pool, stop, |q| {
            let layout = Layout::starting(&q, chips, sizes, Street::Flop)?;
            let cost = layout.cost(&q);
            for (w, n) in width.iter_mut().zip(cost.hands) {
                *w = (*w).max(n)
            }
            b.matrices += cost.matrices;
            if q.players > 2 {
                b.shared += q.index_bytes();
                // The extra zero slot represents two hands sharing a card.
                b.folds += size_of::<f64>();
                // All selections of 0 to 5 off-board cards from 48.
                let mut count = 1;
                for k in 0..=5 {
                    b.folds += count * size_of::<f64>();
                    count = count * (48 - k) / (k + 1);
                }
            }
            // Each private pair is legal on 46 of the 48 rivers.
            b.ranks += 46 * size_of::<Entry>() * cost.hands.iter().sum::<usize>();
            b.cells += cost.cells;
            largest = largest.max(cost.cells);
            Ok(Some(()))
        })?
        else {
            return Ok(None);
        };
        b.hands = cards.hands().map(<[_]>::len);
        b.turns = cards.cards().len();
        b.complete = cards.complete();
        for i in 0..nodes {
            let at = tree.node(i).unwrap();
            if at.street() == Street::Flop
                && let Some(s) = at.actor()
            {
                b.opening += b.hands[s] * at.choices().len();
            }
        }
        // The common strategy, plus each branch's copy used to propagate
        // action reach. Reuse one traversal across all possible turns.
        b.cells += b.opening;
        // Current play, regrets, reach sums, and space to inspect one
        // turn at a time. The final average replaces current play.
        b.strategies = (3 * b.cells + b.opening + largest) * size_of::<f64>();
        b.traversal = buffers(nodes, width, false) + buffers(nodes, b.hands, true);
        if b.shared > 0 {
            b.direct = b.matrices;
            b.shared += crate::table::deals::bunching::RiverIndex::BYTES;
            let terminals = (0..nodes)
                .filter(|&i| tree.node(i).unwrap().actor().is_none())
                .count();
            b.scratch =
                crate::table::turn::prices::index_scratch(terminals, width[0].max(width[1]));
            // A two-turn lesson is faster with direct rows. On longer
            // games use the index only when the complete workspace shrinks.
            b.select_index(b.turns > 2 && b.shared + b.scratch < b.direct);
        }
        Ok(Some(b))
    }
}
