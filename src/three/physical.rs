//! Physical cards for a three-player Hold'em subgame. Public indices use
//! only revealed cards. Each seat also observes its own hand. Keep folded
//! hands blocked until the hand is over.

mod adaptive;
pub use adaptive::{Adaptive, Evaluator, Selection};
mod game;
mod layout;
mod mass;
mod orders;
mod profile;
mod read;
mod runouts;
mod scanned;
mod showdown;
pub use read::{Deck, Next, Outcome, Reading};
pub use runouts::Runouts;
pub use scanned::Scanned;
pub use showdown::{BoardRanks, Scan, TerminalPay};
pub mod study;
mod sweep;
pub use profile::{Decision, Hand, Info, Profile};
pub use sweep::prices::{Analysis, Prices};
mod terminal;
mod train;
pub use game::{Dense, Game, GameCost, Storage};
pub use layout::{Columns, Layout, Stats};
pub use orders::{Orders, RankCost};
pub use train::{
    TrainCost,
    progress::{Estimate, Measurement, Options, Solution, Stop},
};

use super::{Card, Combo, check, parse_board, parse_range};
use std::sync::atomic::AtomicBool;

/// Every positive combination that survives the starting board. Some may
/// have no compatible opponent pair. Weights are the parsed range weights.
pub struct Cards {
    root: Vec<Card>,
    deck: Vec<Card>,
    hands: [Vec<Combo>; 3],
    triples: usize,
}

/// A visible board. Two runouts may have equal showdown indices and still
/// need separate rows because the turn can change the betting history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    cards: [Card; 5],
    len: u8,
    index: u16,
    strength: u16,
}

impl Board {
    pub fn cards(&self) -> &[Card] {
        &self.cards[..usize::from(self.len)]
    }

    /// Zero based within this street and starting board.
    pub fn index(&self) -> usize {
        usize::from(self.index)
    }

    /// Dense index of a final board for comparing hands, ignoring order
    /// only among cards dealt after the starting board.
    pub fn showdown(&self) -> Option<usize> {
        (self.len == 5).then_some(usize::from(self.strength))
    }
}

impl Cards {
    /// A seat can start its range with `all` for all starting hands.
    /// Later entries override weights, e.g. `all, 22:0, KQo:0.5`.
    pub fn new(board: &str, ranges: [&str; 3], cancel: &AtomicBool) -> Result<Self, String> {
        check(cancel)?;
        if board.len() > 64 || ranges.iter().any(|r| r.len() > 16384) {
            return Err("use at most 64 board bytes and 16384 bytes per range".into());
        }
        let root = parse_board(board)?;
        if !(3..=5).contains(&root.len()) {
            return Err("start with a three, four or five card board".into());
        }
        let deck = (0..52).filter(|v| !root.contains(v)).collect();
        let mut hands = [Vec::new(), Vec::new(), Vec::new()];
        for (i, range) in ranges.into_iter().enumerate() {
            check(cancel)?;
            let (first, rest) = range.split_at(range.find(',').unwrap_or(range.len()));
            let expanded;
            let input = if first.trim().eq_ignore_ascii_case("all") {
                expanded = format!("{}{}", crate::table::deals::sample::FULL_RANGE, rest);
                expanded.as_str()
            } else {
                range
            };
            hands[i] = parse_range(input, &root).map_err(|e| format!("seat {}: {e}", i + 1))?;
            if hands[i].is_empty() {
                return Err(format!("seat {} has no hands on this board", i + 1));
            }
        }
        let triples = count(&hands, cancel)?;
        if triples == 0 {
            return Err("the three ranges have no deal with six distinct cards".into());
        }
        Ok(Self {
            root,
            deck,
            hands,
            triples,
        })
    }

    pub fn start(&self) -> &[Card] {
        &self.root
    }

    pub fn hands(&self) -> &[Vec<Combo>; 3] {
        &self.hands
    }

    /// Number of ordered seat assignments, before applying range weights.
    pub fn triples(&self) -> usize {
        self.triples
    }

    /// Public prefixes before removing any private cards. Each parent's
    /// children occupy a contiguous block in ascending card order.
    pub fn boards(&self, len: usize) -> usize {
        self.paths(len, 0)
    }

    /// Number of these paths for each legal private deal. This stays the
    /// same after any fold. Both counts return zero for an invalid street.
    pub fn paths_per_deal(&self, len: usize) -> usize {
        self.paths(len, 6)
    }

    fn paths(&self, len: usize, blocked: usize) -> usize {
        if !(self.root.len()..=5).contains(&len) {
            return 0;
        }
        (self.root.len()..len).map(|i| 52 - i - blocked).product()
    }

    pub fn board(&self, len: usize, index: usize) -> Option<Board> {
        if index >= self.boards(len) {
            return None;
        }
        let mut cards = [0; 5];
        let n = self.root.len();
        cards[..n].copy_from_slice(&self.root);
        let mut strength = index;
        match len - n {
            0 => {}
            1 => cards[n] = self.deck[index],
            _ => {
                let first = index / 48;
                let rem = index % 48;
                let last = rem + usize::from(rem >= first);
                cards[3] = self.deck[first];
                cards[4] = self.deck[last];
                let high = first.max(last);
                strength = high * (high - 1) / 2 + first.min(last);
            }
        }
        Some(Board {
            cards,
            len: len as u8,
            index: index as u16,
            strength: strength as u16,
        })
    }

    /// Look up a board in deal order, including the exact initial prefix.
    pub fn lookup(&self, cards: &[Card]) -> Option<Board> {
        let tail = cards.strip_prefix(&self.root[..])?;
        if cards.len() > 5 {
            return None;
        }
        let mut index = 0;
        for (offset, &card) in tail.iter().enumerate() {
            let slot = self.deck.binary_search(&card).ok()?;
            if tail[..offset].contains(&card) {
                return None;
            }
            let skipped = usize::from(offset == 1 && tail[0] < card);
            index = index * (self.deck.len() - offset) + slot - skipped;
        }
        self.board(cards.len(), index)
    }
}

// Count the largest range by inclusion and exclusion. Each private hand
// touching two of the four blockers has been removed twice, so restore it
// once. Even three unrestricted flop ranges have fewer than 2^31 deals.
fn count(hands: &[Vec<Combo>; 3], cancel: &AtomicBool) -> Result<usize, String> {
    let mut order = hands.each_ref();
    order.sort_unstable_by_key(|v| v.len());
    let [a, b, c] = order;
    let mut singles = [0usize; 52];
    let mut pairs = [0u64; 52];
    for hand in c {
        let [x, y] = hand.cards.map(usize::from);
        singles[x] += 1;
        singles[y] += 1;
        pairs[x] |= 1 << y;
        pairs[y] |= 1 << x;
    }
    let mut total = 0;
    let joint = |x: usize, y: usize| ((pairs[x] >> y) & 1) as usize;
    for left in a {
        check(cancel)?;
        let [x, y] = left.cards.map(usize::from);
        let base = c.len() + joint(x, y) - singles[x] - singles[y];
        for right in b {
            if right.holds(left.cards[0]) || right.holds(left.cards[1]) {
                continue;
            }
            let [u, v] = right.cards.map(usize::from);
            total += base + joint(x, u) + joint(x, v) + joint(y, u) + joint(y, v) + joint(u, v)
                - singles[u]
                - singles[v];
        }
    }
    Ok(total)
}
