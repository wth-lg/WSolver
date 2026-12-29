//! Optional chance storage for a [Layout]. Both learned arrays have the same
//! shape. Use the original template IDs and action order, ignoring physical
//! offsets and strides. Every decision keeps the full starting hand widths.
//!
//! Only use [Mode::Suits] if the rules, initial state, policies, reaches and
//! any external locks respect the same suit maps. The index checks the board,
//! weighted ranges and the starting-street locks in the layout. Update each
//! representative once, then map values back for every member before summing.
//! Keep the original chance denominators.

use super::{Layout, NodeKind};
use crate::equity::symmetry::{Orbit, Permutation, Street, Symmetry};
use chop_solver::cards::Card;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Independent cells for each ordered public history.
    Physical,
    /// Share only under exact symmetries of the history, both ranges and locks.
    Suits,
}

// Subtree cells at this street, per next card and per ordered pair of cards.
#[derive(Clone, Copy, Default)]
struct Counts {
    here: usize,
    next: usize,
    later: usize,
}

/// Owned index. Keep the corresponding layout for decisions and action columns.
pub struct Plan {
    nodes: Box<[Counts]>,
    suits: Option<Box<Symmetry>>,
    dead: u64,
    // Cumulative river counts before each turn class. At most 49 * 48.
    rivers: [u16; 50],
    payload: usize,
}

impl Plan {
    /// Independent of the spot's isomorphism flag and learned-array budget.
    /// Builds no strategy arrays. Check the projection before allocating them.
    pub fn new(layout: &Layout, mode: Mode) -> Result<Self, &'static str> {
        let board = layout.board();
        let suits = if mode == Mode::Suits && board.len() < 5 {
            let s = Symmetry::preserving(board, layout.ranges(), |p| {
                layout
                    .locks
                    .iter()
                    .all(|fixed| fixed.preserved_by(layout.nodes(), p))
            })?;
            (s.permutations().len() > 1).then(|| Box::new(s))
        } else {
            None
        };
        let mut rivers = [0; 50];
        if board.len() == 3 {
            if let Some(s) = &suits {
                for (i, o) in s.root().orbits().iter().enumerate() {
                    let n = s.after_turn(o.representative()).unwrap().orbits().len();
                    rivers[i + 1] = rivers[i] + n as u16;
                }
            } else {
                for (i, x) in rivers.iter_mut().enumerate() {
                    *x = (i * 48) as u16;
                }
            }
        }

        // Preorder puts children after parents. Each coefficient and every
        // packed prefix is bounded by the layout's checked physical cell count.
        const TOO_LARGE: &str = "postflop storage exceeds address space";
        let mut nodes = vec![Counts::default(); layout.nodes().len()];
        for (id, node) in layout.nodes().iter().enumerate().rev() {
            let mut c = Counts::default();
            match &node.kind {
                NodeKind::Decision {
                    own_cells, actions, ..
                } => {
                    c.here = *own_cells;
                    for a in actions {
                        let child = nodes[a.child];
                        c.here = c.here.checked_add(child.here).ok_or(TOO_LARGE)?;
                        c.next = c.next.checked_add(child.next).ok_or(TOO_LARGE)?;
                        c.later = c.later.checked_add(child.later).ok_or(TOO_LARGE)?;
                    }
                }
                NodeKind::Chance { child, .. } => {
                    c.next = nodes[*child].here;
                    c.later = nodes[*child].next;
                }
                NodeKind::Fold { .. } | NodeKind::Showdown { .. } => {}
            }
            nodes[id] = c;
        }
        let mut plan = Self {
            nodes: nodes.into_boxed_slice(),
            suits,
            dead: board.iter().fold(0, |mask, c| mask | (1 << c)),
            rivers,
            payload: 0,
        };
        plan.payload = plan
            .root()
            .cells(0)
            .checked_mul(2 * size_of::<f32>())
            .ok_or(TOO_LARGE)?;
        Ok(plan)
    }

    pub(super) fn symmetry(&self) -> Option<&Symmetry> {
        self.suits.as_deref()
    }

    fn prefix(&self, c: Counts, n: usize) -> usize {
        c.next * n + c.later * usize::from(self.rivers[n])
    }

    pub fn root(&self) -> Cursor<'_> {
        Cursor {
            plan: self,
            dead: self.dead,
            turn: None,
            river: None,
        }
    }

    /// Combined bytes for regrets and strategy sums, both f32.
    pub fn payload_bytes(&self) -> usize {
        self.payload
    }

    /// Logical planner bytes, including suit maps. Excludes the layout,
    /// learned arrays, runout cache, allocator overhead and worker scratch.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + size_of_val(&*self.nodes)
            + self.suits.as_ref().map_or(0, |s| s.retained_bytes())
    }
}

/// Board context for a recursive walk. Start at [Plan::root]. Pass template
/// IDs from this layout at this street. Lookups borrow data without allocating.
#[derive(Clone, Copy)]
pub struct Cursor<'a> {
    plan: &'a Plan,
    dead: u64,
    turn: Option<&'a Permutation>,
    river: Option<&'a Permutation>,
}

/// One contiguous child in both arrays, relative to the current chance node.
pub struct Edge<'a> {
    /// Representative card in the representative parent's suits.
    pub card: Card,
    /// Index into the representative parent's Runouts children.
    pub ordinal: usize,
    pub span: Range<usize>,
    pub next: Cursor<'a>,
    orbit: Option<&'a Orbit>,
}

impl Edge<'_> {
    /// Physical cards sharing this span, in the caller's original suits.
    pub fn members(&self) -> impl Iterator<Item = Card> + '_ {
        let cards = self
            .orbit
            .map_or(std::slice::from_ref(&self.card), Orbit::members);
        cards.iter().map(|&card| match self.next.turn {
            Some(p) if self.next.dead.count_ones() == 5 => p.card(card),
            _ => card,
        })
    }
}

impl<'a> Cursor<'a> {
    fn street(self) -> Option<Street<'a>> {
        let s = self.plan.suits.as_ref()?;
        if self.dead == self.plan.dead {
            Some(s.root())
        } else if self.dead.count_ones() == 4 {
            s.after_turn((self.dead ^ self.plan.dead).trailing_zeros() as Card)
        } else {
            None
        }
    }

    /// Subtree length in each array. At a decision, split off the unchanged
    /// NodeKind::Decision own_cells prefix, then cells(action.child) in order.
    /// A forced action has no local prefix.
    pub fn cells(self, id: usize) -> usize {
        let c = self.plan.nodes[id];
        if c.next == 0 && c.later == 0 {
            return c.here;
        }
        let n = self
            .street()
            .map_or(52 - self.dead.count_ones() as usize, |s| s.orbits().len());
        c.here + self.plan.prefix(c, n)
    }

    /// Physical-to-stored hand maps in turn then river order. None means
    /// identity. Apply each present slice to the preceding row index.
    pub fn inverse_rows(self, seat: usize) -> [Option<&'a [u16]>; 2] {
        [self.turn, self.river].map(|step| step.map(|p| p.inverse_rows(seat)))
    }

    /// Map a physical starting row to its stored row, including both streets.
    /// Seat 0 is OOP and seat 1 is IP.
    pub fn row(self, seat: usize, mut row: usize) -> usize {
        for map in self.inverse_rows(seat).into_iter().flatten() {
            row = map[row] as usize;
        }
        row
    }

    /// Visit each representative once in increasing card order. Include
    /// empty spans, e.g. a runout following an all-in. Pass the chance node ID.
    pub fn edges(self, id: usize) -> impl ExactSizeIterator<Item = Edge<'a>> {
        let mut deck = (!self.dead) & ((1_u64 << 52) - 1);
        let street = self.street();
        let count = if self.dead.count_ones() == 5 {
            0
        } else {
            street.map_or(deck.count_ones() as usize, |s| s.orbits().len())
        };
        (0..count).map(move |i| {
            if let Some(s) = street {
                let orbit = &s.orbits()[i];
                self.edge(id, i, orbit.representative(), Some(orbit))
            } else {
                let card = deck.trailing_zeros() as Card;
                deck &= deck - 1;
                self.edge(id, i, card, None)
            }
        })
    }

    /// Follow a physical card in the original suits. The returned span is
    /// shared with its representative. Continue with [Edge::next] to retain
    /// the inverse maps. Returns None for an illegal card or complete board.
    pub fn deal(mut self, id: usize, card: Card) -> Option<Edge<'a>> {
        if card >= 52 || self.dead.count_ones() == 5 {
            return None;
        }
        let local = self.turn.map_or(card, |t| t.inverse_card(card));
        if self.dead & (1 << local) != 0 {
            return None;
        }
        if let Some(s) = self.street() {
            let step = s.get(local)?;
            if step.representative != local {
                if self.dead.count_ones() == 3 {
                    self.turn = Some(step.map);
                } else {
                    self.river = Some(step.map);
                }
            }
            let orbit = &s.orbits()[step.class];
            Some(self.edge(id, step.class, step.representative, Some(orbit)))
        } else {
            Some(self.edge(id, self.ordinal(local), local, None))
        }
    }

    // If the turn broke the last symmetry, every river now owns
    // a full physical span. The trainer can visit them directly.
    pub(super) fn shared_rivers(self) -> Option<Self> {
        (self.dead.count_ones() == 4 && self.street()?.orbits().len() < 48).then_some(self)
    }

    // Training only descends into representatives, so the other cards
    // in this orbit need one local map and no child cursor or span.
    pub(super) fn other_rows(self, edge: &Edge<'a>, seat: usize) -> [Option<&'a [u16]>; 2] {
        debug_assert!(self.turn.is_none() && self.river.is_none());
        let Some(orbit) = edge.orbit else {
            return [None, None];
        };
        let members = &orbit.members()[1..];
        if members.is_empty() {
            return [None, None];
        }
        // A flop cannot be invariant under a transitive group of four suits.
        debug_assert!(members.len() <= 2);
        let street = self.street().unwrap();
        let rows = |&card| street.get(card).unwrap().map.inverse_rows(seat);
        [members.first().map(rows), members.get(1).map(rows)]
    }

    fn ordinal(self, card: Card) -> usize {
        card as usize - (self.dead & ((1 << card) - 1)).count_ones() as usize
    }

    fn edge(self, id: usize, class: usize, card: Card, orbit: Option<&'a Orbit>) -> Edge<'a> {
        let mut next = self;
        next.dead |= 1 << card;
        let c = self.plan.nodes[id];
        let prefix = |n| self.plan.prefix(c, n);
        Edge {
            card,
            ordinal: self.ordinal(card),
            span: prefix(class)..prefix(class + 1),
            next,
            orbit,
        }
    }
}

#[test]
fn a_turn_can_change_the_number_of_river_classes() {
    let mut spot: crate::Spot =
        crate::from_json(include_bytes!("../../examples/flop.json")).unwrap();
    spot.board = "Qs9s4s".into();
    spot.oop_range = "AA".into();
    spot.ip_range = "KK".into();
    spot.river.bet.push(50.);
    let layout = Layout::new(spot).unwrap();
    let id = layout
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, NodeKind::Chance { stride: 1.., .. }))
        .unwrap();
    let plan = Plan::new(&layout, Mode::Suits).unwrap();
    let mut turns = plan.root().edges(id);
    let clubs = turns.next().unwrap();
    let spades = turns.next().unwrap();
    assert_eq!(clubs.members().collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(clubs.span, 0..35 * 48);
    assert_eq!(spades.span, 35 * 48..(35 + 22) * 48);
    assert_eq!(plan.root().deal(id, 2).unwrap().span, clubs.span);
}
