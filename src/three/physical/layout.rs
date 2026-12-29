use super::{Cards, check};
use crate::table::streets::{Sizes, Start, Street, Tree};
use std::sync::atomic::AtomicBool;

/// Counts all public copies, including hands blocked by later board cards.
/// An extra wager depends on its public line, even at the same chip price.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub decisions: usize,
    pub terminals: usize,
    /// Private rows with two or more actions.
    pub rows: usize,
    /// Entries in a single strategy array.
    pub cells: usize,
    /// Deal visits in a complete leaf sweep for one seat, before skipping collisions.
    pub visits: u64,
    /// Contested ends that still need at least one public card.
    pub runouts: usize,
    /// Public geometry and block indices. Excludes cards and solver storage.
    pub geometry_bytes: usize,
}

/// Each action owns a column of the acting player's hands, in the order of
/// [Cards::hands]. Forced decisions have one choice and need no storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Columns {
    pub seat: usize,
    pub hands: usize,
    pub actions: usize,
    pub(super) start: usize,
}

impl Columns {
    pub fn cell(&self, hand: usize, action: usize) -> Option<usize> {
        if self.actions < 2 || action >= self.actions || hand >= self.hands {
            return None;
        }
        self.start
            .checked_add(action.checked_mul(self.hands)?)?
            .checked_add(hand)
    }
}

/// A preview of the full strategy indexing. Holds one
/// copy of the public betting tree and no strategy or showdown table.
pub struct Layout {
    pub(super) cards: Cards,
    pub(super) map: Map,
}

pub(super) struct Map {
    pub(super) locks: super::lock::Bindings,
    pub(super) tree: Tree,
    pub(super) blocks: Vec<Block>,
    pub(super) stats: Stats,
    pub(super) stacks: [u32; 3],
}

// For one public board, local cells come first. Each action follows with
// all public copies of that child's subtree. Siblings use disjoint slices.
#[derive(Clone, Copy, Default)]
pub(super) struct Block {
    pub(super) parent: usize,
    pub(super) offset: usize,
    pub(super) span: usize,
    pub(super) copies: usize,
    pub(super) local: usize,
    pub(super) len: usize,
    pub(super) width: usize,
    pub(super) first: usize,
    pub(super) actor: Option<usize>,
}

impl Cards {
    pub fn layout(
        self,
        start: Start,
        sizes: &Sizes,
        max_nodes: usize,
        cancel: &AtomicBool,
    ) -> Result<Layout, String> {
        check(cancel)?;
        let stacks = start
            .stacks
            .as_slice()
            .try_into()
            .map_err(|_| "supply three stacks")?;
        let street = match self.root.len() {
            3 => Street::Flop,
            4 => Street::Turn,
            _ => Street::River,
        };
        if street != start.street {
            return Err("the start street must match the board".into());
        }
        let tree = Tree::with_sizes(start, sizes, max_nodes)?;
        check(cancel)?;
        if usize::BITS < 64 {
            return Err("physical three-seat layouts require 64-bit indices".into());
        }
        let mut blocks = vec![Block::default(); tree.node_count()];
        let mut stats = Stats {
            geometry_bytes: tree.storage_bytes()
                + size_of::<Map>()
                + blocks.capacity() * size_of::<Block>(),
            ..Default::default()
        };
        // Process children first. The public cap is 262144 nodes. Each
        // node sees at most 2352 boards, 1176 hands and seven choices.
        for i in (0..tree.node_count()).rev() {
            check(cancel)?;
            let node = tree.node(i).unwrap();
            let len = node.board_len();
            let boards = self.boards(len);
            let mut block = Block {
                len,
                actor: node.actor(),
                ..Default::default()
            };
            if let Some(seat) = node.actor() {
                stats.decisions += boards;
                block.width = node.choices().len();
                if block.width > 1 {
                    let hands = self.hands[seat].len();
                    stats.rows += hands * boards;
                    block.local = hands * block.width;
                    block.span = block.local;
                }
                for (_, child) in node.choices() {
                    if block.first == 0 {
                        block.first = child.index();
                    }
                    let sub = &mut blocks[child.index()];
                    sub.copies = self.boards(sub.len) / boards;
                    sub.offset = block.span;
                    sub.parent = i;
                    block.span = block
                        .span
                        .checked_add(
                            sub.span
                                .checked_mul(sub.copies)
                                .ok_or("too many board copies")?,
                        )
                        .ok_or("too many strategy entries")?;
                }
            } else {
                stats.terminals += boards;
                if len < 5 && node.live_mask().count_ones() > 1 {
                    stats.runouts += boards;
                }
            }
            blocks[i] = block;
        }
        // A skipped starting street can leave more than one public root.
        let root = &mut blocks[0];
        root.copies = self.boards(root.len);
        stats.cells = root
            .span
            .checked_mul(root.copies)
            .ok_or("too many strategy entries")?;
        stats.visits = stats.terminals as u64 * self.triples as u64;
        Ok(Layout {
            cards: self,
            map: Map {
                locks: Default::default(),
                tree,
                blocks,
                stats,
                stacks,
            },
        })
    }
}

impl Layout {
    pub fn cards(&self) -> &Cards {
        &self.cards
    }
    pub fn tree(&self) -> &Tree {
        &self.map.tree
    }
    pub fn stats(&self) -> Stats {
        self.map.stats
    }
    pub fn stacks(&self) -> [u32; 3] {
        self.map.stacks
    }

    /// Supply exactly the cards visible at this betting decision. A
    /// terminal, foreign board or unrevealed future card returns None.
    pub fn columns(&self, node: usize, board: &[super::Card]) -> Option<Columns> {
        self.map.columns(&self.cards, node, board)
    }
}

impl Map {
    pub(super) fn columns(
        &self,
        cards: &Cards,
        node: usize,
        board: &[super::Card],
    ) -> Option<Columns> {
        let mut prefix = cards.lookup(board)?.index();
        let b = *self.blocks.get(node)?;
        let seat = b.actor?;
        if b.len != board.len() {
            return None;
        }
        let mut i = node;
        let mut start = 0;
        loop {
            let entry = self.blocks[i];
            start += entry.offset + (prefix % entry.copies) * entry.span;
            prefix /= entry.copies;
            if i == 0 {
                break;
            }
            i = entry.parent;
        }
        Some(Columns {
            seat,
            hands: cards.hands[seat].len(),
            actions: b.width,
            start,
        })
    }
}
