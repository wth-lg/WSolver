//! Physical Hold'em runouts for [crate::postflop::Layout]. Visit children in
//! slice order, using each ordinal with the layout's chance stride. Opposite
//! turn and river orders share only the read-only [Board], never strategy cells.

use super::{
    Card, Combo,
    sweep::{Board, Rows, board_mask},
    symmetry::{Street, Symmetry},
};
use rayon::{ThreadPool, prelude::*};
use std::sync::atomic::{AtomicBool, Ordering};

/// An ordered public path within one [Runouts] index.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Index {
    path: u16,
    plan: u16,
}

/// One public transition, including cards that block all private deals.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Child {
    /// Native card ID, usable with `chop_solver::cards::card_name`.
    pub card: Card,
    pub index: Index,
}

struct Blockers {
    offsets: [u16; 53],
    rows: Box<[u16]>,
}

impl Blockers {
    fn new(range: &[Combo]) -> Self {
        let mut offsets = [0; 53];
        let mut rows = Vec::with_capacity(2 * range.len());
        for card in 0..52 {
            for (row, h) in range.iter().enumerate() {
                if h.holds(card) {
                    rows.push(row as u16);
                }
            }
            offsets[card as usize + 1] = rows.len() as u16;
        }
        Self {
            offsets,
            rows: rows.into_boxed_slice(),
        }
    }
}

/// One immutable plan per distinct public card set. Construction borrows both
/// starting ranges. Lookups and traversal require no heap allocations.
pub struct Runouts {
    plans: Box<[Board]>,
    children: Box<[Child]>,
    fanout: usize,
    blockers: [Blockers; 2],
}

impl Runouts {
    pub const ROOT: Index = Index { path: 0, plan: 0 };

    /// Conservative upper bound on [Self::retained_bytes], in bytes. Validates
    /// the same cards and starting rows as [Board::new] without building plans.
    pub fn estimate(board: &[Card], ranges: [&[Combo]; 2]) -> Result<usize, &'static str> {
        board_mask(board)?;
        Rows::new(ranges)?;
        Ok(Self::bound(board.len(), ranges))
    }

    fn bound(street: usize, ranges: [&[Combo]; 2]) -> usize {
        // Fixed deck, at most 1326 starting rows per seat. Each hand is live
        // on at most 47 turns and C(47,2) final sets from a flop. Each live
        // river row adds at most one tier, even with disjoint ranges.
        let (plans, edges, partial, finals) = match street {
            3 => (1 + 49 + 49 * 48 / 2, 49 + 49 * 48, 1 + 47, 47 * 46 / 2),
            4 => (1 + 48, 48, 1, 46),
            _ => (1, 0, 0, 1),
        };
        let rows = ranges[0].len() + ranges[1].len();
        size_of::<Self>()
            + plans * size_of::<Board>()
            + edges * size_of::<Child>()
            + 2 * rows * size_of::<u16>()
            + Board::heap_bound(rows * (partial + finals), rows * finals)
    }

    /// Build the sole plan after the trainer has checked the runout budget.
    pub(crate) fn river(board: &[Card; 5], ranges: [&[Combo]; 2]) -> Result<Self, &'static str> {
        Ok(Self {
            plans: Box::new([Board::new(board, ranges)?]),
            children: Box::default(),
            fanout: 0,
            blockers: ranges.map(Blockers::new),
        })
    }

    /// Reject a cap below the estimate before allocating any plan. Only the
    /// supplied pool builds boards. Cancellation is checked before setup,
    /// between boards and before returning. An interrupted build returns no index.
    pub fn new(
        board: &[Card],
        ranges: [&[Combo]; 2],
        pool: &ThreadPool,
        max_bytes: usize,
        cancel: &AtomicBool,
    ) -> Result<Self, &'static str> {
        Self::build(board, ranges, pool, max_bytes, cancel, None)
    }

    // Compact alone can restrict Board lookups to the two levels of its
    // representative walk. Keep physical ordinals and the full v2 bound.
    pub(crate) fn build(
        board: &[Card],
        ranges: [&[Combo]; 2],
        pool: &ThreadPool,
        max_bytes: usize,
        cancel: &AtomicBool,
        sharing: Option<&Symmetry>,
    ) -> Result<Self, &'static str> {
        let check = || {
            if cancel.load(Ordering::Relaxed) {
                Err("runout build cancelled")
            } else {
                Ok(())
            }
        };
        check()?;
        let dead = board_mask(board)?;
        let rows = Rows::new(ranges)?;
        if Self::bound(board.len(), ranges) > max_bytes {
            return Err("runout index exceeds byte budget");
        }
        let deck: Vec<Card> = (0..52).filter(|&card| dead & (1 << card) == 0).collect();
        let mut cards = [0; 5];
        cards[..board.len()].copy_from_slice(board);
        let mut sets = vec![(cards, board.len())];
        // At most 1 + 49 + 1176 plans and 2401 paths. An unvisited
        // edge must never resolve to the root or another board.
        const UNUSED: u16 = u16::MAX;
        let representatives = |street: Street<'_>| {
            street
                .orbits()
                .iter()
                .fold(0u64, |mask, orbit| mask | (1 << orbit.representative()))
        };
        let first = sharing.map_or(u64::MAX, |s| representatives(s.root()));
        let mut children = Vec::new();
        if board.len() < 5 {
            for &card in &deck {
                let path = (children.len() + 1) as u16;
                let plan = if first & (1 << card) != 0 {
                    cards[board.len()] = card;
                    let id = sets.len() as u16;
                    sets.push((cards, board.len() + 1));
                    id
                } else {
                    UNUSED
                };
                children.push(Child {
                    card,
                    index: Index { path, plan },
                });
            }
        }
        let fanout = children.len();
        if board.len() == 3 {
            // Either order can be the only visited one. Allocate on the
            // first visit and always rank the same canonical card order.
            let mut pairs = [[UNUSED; 52]; 52];
            for &turn in &deck {
                let rivers = match sharing {
                    None => u64::MAX,
                    Some(_) if first & (1 << turn) == 0 => 0,
                    Some(s) => representatives(s.after_turn(turn).ok_or("missing shared turn")?),
                };
                for &card in &deck {
                    if turn == card {
                        continue;
                    }
                    let plan = if rivers & (1 << card) == 0 {
                        UNUSED
                    } else {
                        let (a, b) = (turn.min(card), turn.max(card));
                        let id = &mut pairs[a as usize][b as usize];
                        if *id == UNUSED {
                            cards[3] = a;
                            cards[4] = b;
                            *id = sets.len() as u16;
                            sets.push((cards, 5));
                        }
                        *id
                    };
                    let path = (children.len() + 1) as u16;
                    children.push(Child {
                        card,
                        index: Index { path, plan },
                    });
                }
            }
        }
        let plans = pool.install(|| {
            sets.par_iter()
                .map(|(cards, len)| {
                    check()?;
                    Board::from_rows(&cards[..*len], &rows)
                })
                .collect::<Result<Vec<_>, _>>()
        })?;
        let result = Self {
            plans: plans.into_boxed_slice(),
            children: children.into_boxed_slice(),
            fanout,
            blockers: ranges.map(Blockers::new),
        };
        check()?;
        Ok(result)
    }

    /// Pass [Self::ROOT] or an index obtained from this instance.
    pub fn board(&self, index: Index) -> &Board {
        &self.plans[index.plan as usize]
    }

    /// Ascending card IDs outside the current public board. Rivers have no children.
    pub fn children(&self, index: Index) -> &[Child] {
        match index.path {
            0 => &self.children[..self.fanout],
            1..=49 if self.fanout == 49 => {
                let start = 49 + (index.path as usize - 1) * 48;
                &self.children[start..start + 48]
            }
            _ => &[],
        }
    }

    /// Divide the sum across public children by this count for each legal
    /// private deal. Four private cards are unavailable. Returns None on the river.
    pub fn denominator(&self, index: Index) -> Option<usize> {
        self.children(index).len().checked_sub(4)
    }

    /// Starting rows containing this card, in input order. Zero these on
    /// descent even if the parent already blocked some. Seat 0 is OOP.
    /// Panics for a seat outside 0..2 or card outside 0..52.
    pub fn blocked(&self, seat: usize, card: Card) -> &[u16] {
        let b = &self.blockers[seat];
        let c = card as usize;
        &b.rows[b.offsets[c] as usize..b.offsets[c + 1] as usize]
    }

    /// Count of distinct board plans, including the root and partial boards.
    pub fn plan_count(&self) -> usize {
        self.plans.len()
    }

    /// Logical bytes including this struct, all plans and their heap payloads,
    /// edges and row indices. Excludes allocator, worker and construction overhead.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + size_of_val(&*self.plans)
            + size_of_val(&*self.children)
            + self.plans.iter().map(Board::heap_bytes).sum::<usize>()
            + self
                .blockers
                .iter()
                .map(|b| size_of_val(&*b.rows))
                .sum::<usize>()
    }
}

#[test]
fn swapped_cards_keep_their_paths_but_share_the_showdown() {
    use super::{parse_board, parse_range};
    let flop = parse_board("Qs9h4d").unwrap();
    let hands = parse_range("AcAs,7d6s", &flop).unwrap();
    let ranges = [hands.as_slice(); 2];
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let bound = Runouts::estimate(&flop, ranges).unwrap();
    let tree = Runouts::new(&flop, ranges, &pool, bound, &AtomicBool::new(false)).unwrap();
    let turns = tree.children(Runouts::ROOT);
    let ab = tree.children(turns[0].index)[0];
    let ba = tree.children(turns[1].index)[0];
    assert_eq!((ab.card, ba.card), (turns[1].card, turns[0].card));
    assert_ne!(ab.index, ba.index);
    assert!(std::ptr::eq(tree.board(ab.index), tree.board(ba.index)));
    assert_eq!(tree.plan_count(), 1 + 49 + 1176);
    assert!(tree.retained_bytes() <= bound);
}
