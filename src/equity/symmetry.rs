//! Exact suit symmetries for a fixed public history and two weighted starting ranges.
//!
//! Reuse a representative only if the game, policies, reaches and external locks
//! also agree under the same permutation. This index checks only cards and ranges.
//! Otherwise visit physical children directly. To sum chance values, map each
//! physical row back to its representative row before adding. Multiplying a
//! single row by orbit size can change the result. Legal deal denominators
//! remain 45 on the flop and 44 on the turn.

use super::{
    COMBOS, Card, Combo, combo_index, rank, suit,
    sweep::{Rows, board_mask},
};

fn image(card: Card, suits: &[u8; 4]) -> Card {
    rank(card) * 4 + suits[suit(card) as usize]
}

/// A reversible renaming of suits and of both seats' original hand rows.
/// Seat 0 is OOP, seat 1 is IP. Cards use native IDs 0..52.
pub struct Permutation {
    suits: [u8; 4],
    inverse: [u8; 4],
    forward: [Box<[u16]>; 2],
    backward: [Box<[u16]>; 2],
}

impl Permutation {
    pub fn card(&self, card: Card) -> Card {
        image(card, &self.suits)
    }

    pub fn inverse_card(&self, card: Card) -> Card {
        image(card, &self.inverse)
    }

    /// Source row to destination row.
    pub fn rows(&self, seat: usize) -> &[u16] {
        &self.forward[seat]
    }

    /// Index a representative value vector by this map at the physical row.
    pub fn inverse_rows(&self, seat: usize) -> &[u16] {
        &self.backward[seat]
    }

    fn build(suits: [u8; 4], ranges: [&[Combo]; 2], lookup: &[[u16; COMBOS]; 2]) -> Option<Self> {
        let mut inverse = [0; 4];
        for (i, &s) in suits.iter().enumerate() {
            inverse[s as usize] = i as u8;
        }
        let mut forward = ranges.map(|r| Vec::with_capacity(r.len()));
        let mut backward = ranges.map(|r| vec![0; r.len()]);
        for (seat, range) in ranges.into_iter().enumerate() {
            for (i, h) in range.iter().enumerate() {
                let [a, b] = h.cards.map(|c| image(c, &suits));
                let j = lookup[seat][combo_index(a.min(b), a.max(b))];
                // A bijection preserving every present row also preserves absence.
                // An explicitly supplied zero still needs a matching row.
                if range.get(j as usize)?.weight.to_bits() != h.weight.to_bits() {
                    return None;
                }
                forward[seat].push(j);
                backward[seat][j as usize] = i as u16;
            }
        }
        Some(Self {
            suits,
            inverse,
            forward: forward.map(Vec::into_boxed_slice),
            backward: backward.map(Vec::into_boxed_slice),
        })
    }
}

/// All interchangeable next cards of one rank, ordered by native card ID.
pub struct Orbit {
    cards: [Card; 4],
    len: u8,
}

impl Orbit {
    pub fn representative(&self) -> Card {
        self.cards[0]
    }

    pub fn members(&self) -> &[Card] {
        &self.cards[..self.len as usize]
    }
}

/// One physical next card's position in the ordered orbits.
#[derive(Clone, Copy)]
pub struct Transition<'a> {
    /// Zero-based index in [Street::orbits].
    pub class: usize,
    pub representative: Card,
    /// Maps the representative to the requested card, fixing the previous streets.
    pub map: &'a Permutation,
}

struct Table {
    orbits: Box<[Orbit]>,
    // Class and permutation IDs per physical card. 255 marks an unavailable card.
    entries: [[u8; 2]; 52],
}

impl Table {
    fn new(dead: u64, turn: Option<Card>, group: &[Permutation]) -> Self {
        let mut orbits = Vec::new();
        let mut entries = [[u8::MAX; 2]; 52];
        for card in 0..52 {
            if dead & (1 << card) != 0 || entries[card as usize][0] != u8::MAX {
                continue;
            }
            let mut orbit = Orbit {
                cards: [0; 4],
                len: 0,
            };
            // The identity comes first. Keep the first map to each card.
            for (id, p) in group.iter().enumerate() {
                if turn.is_some_and(|t| p.card(t) != t) {
                    continue;
                }
                let dest = p.card(card);
                let entry = &mut entries[dest as usize];
                if entry[0] == u8::MAX {
                    *entry = [orbits.len() as u8, id as u8];
                    orbit.cards[orbit.len as usize] = dest;
                    orbit.len += 1;
                }
            }
            orbit.cards[..orbit.len as usize].sort_unstable();
            orbits.push(orbit);
        }
        Self {
            orbits: orbits.into_boxed_slice(),
            entries,
        }
    }
}

/// Borrowed next-card index for one public history. All lookups are allocation-free.
#[derive(Clone, Copy)]
pub struct Street<'a> {
    table: &'a Table,
    group: &'a [Permutation],
}

impl<'a> Street<'a> {
    /// Ascending representatives, including cards that block every private deal.
    pub fn orbits(&self) -> &'a [Orbit] {
        &self.table.orbits
    }

    /// None for invalid cards, previously dealt public cards or a complete board.
    pub fn get(&self, card: Card) -> Option<Transition<'a>> {
        let &[class, id] = self.table.entries.get(card as usize)?;
        Some(Transition {
            class: class as usize,
            representative: self.orbits().get(class as usize)?.representative(),
            map: &self.group[id as usize],
        })
    }
}

/// Immutable suit maps for a flop, turn or river and both starting ranges.
pub struct Symmetry {
    group: Box<[Permutation]>,
    root: Table,
    turns: [u8; 52],
    rivers: Box<[Table]>,
}

impl Symmetry {
    /// The first three cards form an unordered flop. Later cards stay fixed
    /// individually. Every supplied combo, even if blocked, must map to a row
    /// with the identical weight bits. Input row order can differ by seat.
    pub fn new(board: &[Card], ranges: [&[Combo]; 2]) -> Result<Self, &'static str> {
        Self::preserving(board, ranges, |_| true)
    }

    // Keep a subgroup of the board and range symmetries. The additional
    // condition must preserve identity, composition and inverses. Apply it
    // before grouping cards so even nested river maps obey it.
    pub(crate) fn preserving(
        board: &[Card],
        ranges: [&[Combo]; 2],
        keep: impl Fn(&Permutation) -> bool,
    ) -> Result<Self, &'static str> {
        let dead = board_mask(board)?;
        Rows::new(ranges)?;
        let lookup = ranges.map(|range| {
            let mut indices = [u16::MAX; COMBOS];
            for (i, h) in range.iter().enumerate() {
                let [a, b] = h.cards;
                indices[combo_index(a.min(b), a.max(b))] = i as u16;
            }
            indices
        });
        let mut group = Vec::new();
        // Choose three distinct suit images. Their sum fixes the fourth.
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    if a == b || b == c || a == c {
                        continue;
                    }
                    let suits = [a, b, c, 6 - a - b - c];
                    if board[..3]
                        .iter()
                        .all(|&x| board[..3].contains(&image(x, &suits)))
                        && board[3..].iter().all(|&x| image(x, &suits) == x)
                        && let Some(p) = Permutation::build(suits, ranges, &lookup)
                        && keep(&p)
                    {
                        group.push(p);
                    }
                }
            }
        }
        debug_assert!(group.first().is_some_and(|p| p.suits == [0, 1, 2, 3]));
        let root = Table::new(if board.len() == 5 { u64::MAX } else { dead }, None, &group);
        let mut turns = [u8::MAX; 52];
        let mut rivers = Vec::new();
        if board.len() == 3 {
            for turn in 0..52 {
                if dead & (1 << turn) == 0 {
                    turns[turn as usize] = rivers.len() as u8;
                    rivers.push(Table::new(dead | (1 << turn), Some(turn), &group));
                }
            }
        }
        Ok(Self {
            group: group.into_boxed_slice(),
            root,
            turns,
            rivers: rivers.into_boxed_slice(),
        })
    }

    /// All valid permutations in lexicographic suit order, identity first.
    pub fn permutations(&self) -> &[Permutation] {
        &self.group
    }

    pub fn root(&self) -> Street<'_> {
        Street {
            table: &self.root,
            group: &self.group,
        }
    }

    /// For a flop start, restrict the group to maps fixing this physical turn.
    pub fn after_turn(&self, turn: Card) -> Option<Street<'_>> {
        let id = *self.turns.get(turn as usize)?;
        Some(Street {
            table: self.rivers.get(id as usize)?,
            group: &self.group,
        })
    }

    /// Map a physical turn and river from a flop start. The river transition
    /// lives under the representative turn. Apply the turn inverse then the
    /// river inverse to a physical hand row to read its representative value.
    pub fn runout(&self, turn: Card, river: Card) -> Option<[Transition<'_>; 2]> {
        let first = self.root().get(turn)?;
        if river >= 52 {
            return None;
        }
        let second = self
            .after_turn(first.representative)?
            .get(first.map.inverse_card(river))?;
        Some([first, second])
    }

    /// Logical bytes including the index and all owned slices, excluding allocator overhead.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + size_of_val(&*self.group)
            + size_of_val(&*self.rivers)
            + self
                .group
                .iter()
                .flat_map(|p| p.forward.iter().chain(&p.backward))
                .map(|rows| size_of_val(&**rows))
                .sum::<usize>()
            + std::iter::once(&self.root)
                .chain(&self.rivers)
                .map(|t| size_of_val(&*t.orbits))
                .sum::<usize>()
    }
}

#[test]
fn a_three_suit_cycle_maps_the_river_under_the_representative_turn() {
    use super::{parse_board, parse_range};

    let board = parse_board("Qs9s4s").unwrap();
    let mut us = parse_range("AcKd,AdKh,AhKc", &board).unwrap();
    let them = parse_range("JJ", &board).unwrap();
    let s = Symmetry::new(&board, [&us, &them]).unwrap();
    assert_eq!(s.permutations().len(), 3);
    // The cycle sends clubs to diamonds and hearts to clubs.
    let [turn, river] = s.runout(1, 4).unwrap(); // 2d, 3c
    assert_eq!((turn.representative, river.representative), (0, 6)); // 2c, 3h
    assert_eq!(s.after_turn(1).unwrap().orbits().len(), 48);
    us[0].weight = us[0].weight.next_down();
    let changed = Symmetry::new(&board, [&us, &them]).unwrap();
    assert_eq!(changed.permutations().len(), 1);
}
