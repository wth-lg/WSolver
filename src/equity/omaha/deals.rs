//! Exact heads-up PLO4 high chance on a fixed flop, turn or river.
//!
//! A [World] is a complete private deal and public runout. Keep it private.
//! At each betting node share strategy across all worlds with the same
//! [World::key] for the actor and street. Only use [World::order] at showdown.
//! Earlier prefixes of a fixed turn or river still condition on that input.
//! Hand IDs and world indices are local to a single [Plan].
//!
//! Use [estimate] before [exact]. The board can be up to 64 bytes and each
//! explicit [range](super::parse_range) up to 64 KiB. The first three cards
//! are sorted. Each legal private pair has 41 × 40 ordered flop runouts,
//! 40 possible rivers from a turn, or one outcome on a fixed river.

mod build;
pub use build::{Estimate, MAX_HANDS, MAX_WORLDS, Options, Scope, Shape, estimate, exact, shape};

use super::Combo;
use chop_solver::cards::Card;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Seat {
    Oop,
    Ip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Street {
    Flop = 3,
    Turn = 4,
    River = 5,
}

/// Dense index into [Plan::hands] for one seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HandId {
    pub seat: Seat,
    pub index: u16,
}

/// Only the acting hand and visible public cards. Keep betting nodes separate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub hand: HandId,
    street: Street,
    cards: [Card; 5],
}

impl Key {
    pub fn board(&self) -> &[Card] {
        &self.cards[..self.street as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct World {
    /// Normalized once across all legal pairs and ordered runouts.
    pub probability: f64,
    /// OOP compared with IP. Greater wins for OOP, Equal splits.
    pub order: Ordering,
    hands: [u16; 2],
    board: [Card; 5],
}

impl World {
    pub fn hand(&self, seat: Seat) -> HandId {
        HandId {
            seat,
            index: self.hands[seat as usize],
        }
    }

    /// Only the flop is sorted. Turn and river stay in deal order.
    pub fn board(&self, street: Street) -> &[Card] {
        &self.board[..street as usize]
    }

    pub fn key(&self, seat: Seat, street: Street) -> Key {
        let mut cards = [0; 5];
        cards[..street as usize].copy_from_slice(self.board(street));
        Key {
            hand: self.hand(seat),
            street,
            cards,
        }
    }
}

/// All hidden possibilities for this decision, in [Plan::worlds] order.
#[derive(Debug)]
pub struct Group<'a> {
    pub key: Key,
    pub worlds: &'a [u32],
}

pub struct Plan {
    scope: Scope,
    hands: [Box<[Combo]>; 2],
    worlds: Vec<World>,
    members: [Vec<u32>; 2],
    start: Street,
}

impl Plan {
    pub fn scope(&self) -> Scope {
        self.scope
    }
    pub fn start(&self) -> Street {
        self.start
    }

    /// Original frequencies in canonical order, excluding public blockers.
    /// Holdings blocked by every opponent have no group.
    pub fn hands(&self, seat: Seat) -> &[Combo] {
        &self.hands[seat as usize]
    }

    pub fn hand(&self, id: HandId) -> Option<&Combo> {
        self.hands(id.seat).get(usize::from(id.index))
    }

    /// Ordered by board, then OOP and IP hand IDs.
    pub fn worlds(&self) -> &[World] {
        &self.worlds
    }

    /// This plan and its allocated array payloads, excluding allocator overhead.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.hands.iter().map(|h| size_of_val(&**h)).sum::<usize>()
            + self.worlds.capacity() * size_of::<World>()
            + self
                .members
                .iter()
                .map(|v| v.capacity() * size_of::<u32>())
                .sum::<usize>()
    }

    /// In hand order, then public prefix order. Each world occurs once.
    pub fn groups(&self, seat: Seat, street: Street) -> impl Iterator<Item = Group<'_>> {
        let key = move |i: u32| self.worlds[i as usize].key(seat, street);
        self.members[seat as usize]
            .chunk_by(move |&a, &b| key(a) == key(b))
            .map(move |worlds| Group {
                key: key(worlds[0]),
                worlds,
            })
    }

    /// Binary search in the same index used by [Self::groups].
    pub fn find(&self, key: Key) -> Option<Group<'_>> {
        let seat = key.hand.seat;
        let members = &self.members[seat as usize];
        let at = |i: u32| self.worlds[i as usize].key(seat, key.street);
        let start = members.partition_point(|&i| at(i) < key);
        let len = members[start..].partition_point(|&i| at(i) == key);
        (len != 0).then(|| Group {
            key,
            worlds: &members[start..start + len],
        })
    }

    /// Look up a holding in any card order and a visible flop, turn or river.
    /// Invalid, blocked and unsupported combinations return None.
    pub fn lookup(&self, seat: Seat, mut hand: [Card; 4], board: &[Card]) -> Option<Group<'_>> {
        let street = match board.len() {
            3 => Street::Flop,
            4 => Street::Turn,
            5 => Street::River,
            _ => return None,
        };
        hand.sort_unstable_by(|a, b| b.cmp(a));
        let index = self
            .hands(seat)
            .binary_search_by_key(&hand, |h| h.cards)
            .ok()?;
        let mut cards = [0; 5];
        cards[..board.len()].copy_from_slice(board);
        cards[..3].sort_unstable();
        self.find(Key {
            hand: HandId {
                seat,
                index: index as u16,
            },
            street,
            cards,
        })
    }
}

#[test]
fn hidden_cards_share_the_turn_but_reversed_runouts_do_not() {
    use Seat::Oop;
    use Street::{Flop, River, Turn};
    let plan = exact(
        "Ah7h2c",
        ["KhQhJcTc", "Ac7d6s5s,QcQsJdTd:0.25"],
        Options::default(),
        &false.into(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(plan.worlds().len(), 2 * 41 * 40);
    assert_eq!(plan.groups(Oop, Flop).count(), 1);
    let first = &plan.worlds()[0];
    let hand = plan.hand(first.hand(Oop)).unwrap().cards;
    let turn = plan.find(first.key(Oop, Turn)).unwrap();
    assert_eq!(turn.worlds.len(), 2 * 40);
    let mut reversed = first.board;
    reversed.swap(3, 4);
    let other = plan.lookup(Oop, hand, &reversed).unwrap();
    let twin = &plan.worlds()[other.worlds[0] as usize];
    assert_eq!(first.order, twin.order);
    assert_eq!(first.probability, twin.probability);
    assert_ne!(first.key(Oop, Turn), twin.key(Oop, Turn));
    assert_ne!(first.key(Oop, River), twin.key(Oop, River));
}

#[test]
fn single_river_pair_fits_the_projected_storage() {
    let board = "Ah7h2c4s3d";
    let ranges = ["KhQhJcTc", "Ac7d6s5s"];
    let options = Options::default();
    let budget = estimate(board, ranges, options.threads).unwrap();
    let plan = exact(board, ranges, options, &false.into())
        .unwrap()
        .unwrap();
    assert_eq!(plan.retained_bytes(), budget.retained_bytes);
    assert_eq!(plan.worlds()[0].probability, 1.);
}
