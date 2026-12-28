//! Uniform chance for [super::streets::Tree::button_and_blinds].
//!
//! Draw six ordered private hands and one common runout. The first three
//! seats always fold. Their cards still block all later hands and the board.
//! A strategy sees only the public node and [Observation]. In particular,
//! the flop grouping shares decisions on different physical boards. This
//! is a deliberate approximation, even with symmetric starting ranges.

pub mod chart;
pub mod evaluate;
pub mod flop;
mod plan;
pub mod practice;
mod runouts;
mod train;
pub use super::sampled::{Coverage, Options};
use super::{deals::sample::Sample, heads_up::class_index, streets::Street};
use crate::equity::multiway::sample::Sampler;
use chop_solver::cards::{Card, rank, suit};
pub use runouts::Runouts;
pub use train::{Profile, Row, Rule, train, train_rule};

/// Bump when the meaning or ordering of an observation changes.
pub const FEATURE_VERSION: u8 = 1;

/// Made hand on the flop using the five cards seen by the acting player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Made {
    HighCard,
    /// A board-only pair or a pair below the top board rank.
    OtherPair,
    /// Top pair made with a hole card, or a pocket pair above the board.
    TopPairOrOverpair,
    TwoPairOrBetter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Feature {
    pub made: Made,
    /// Exactly four of a suit.
    pub four_flush: bool,
    /// Four distinct ranks in a five-rank straight window, including A2345.
    /// A made straight clears this flag.
    pub four_straight: bool,
}

impl Feature {
    /// Four bits. Code 15 is impossible with five cards. A made straight
    /// clears the straight flag, a flush has five of one suit, and two pair
    /// or trips leave at most three distinct ranks.
    pub fn index(self) -> usize {
        self.made as usize + 4 * usize::from(self.four_flush) + 8 * usize::from(self.four_straight)
    }

    fn of(hand: [Card; 2], flop: [Card; 3]) -> Self {
        let mut suits = [0u8; 4];
        let mut ranks = 0u16;
        let mut pair = 0u16;
        for c in flop.into_iter().chain(hand) {
            let bit = 1u16 << rank(c);
            pair |= ranks & bit;
            ranks |= bit;
            suits[suit(c) as usize] += 1;
        }
        let suited = suits.into_iter().max().unwrap();
        let high = (0..9)
            .map(|i| (ranks & (0x1f << i)).count_ones())
            .max()
            .unwrap();
        let run = high.max((ranks & 0x100f).count_ones());
        let made = if suited == 5 || run == 5 || ranks.count_ones() <= 3 {
            Made::TwoPairOrBetter
        } else if pair == 0 {
            Made::HighCard
        } else {
            let top = flop.map(rank).into_iter().max().unwrap();
            if pair >= (1 << top) && hand.iter().any(|&c| pair == (1 << rank(c))) {
                Made::TopPairOrOverpair
            } else {
                Made::OtherPair
            }
        };
        Self {
            made,
            four_flush: suited == 4,
            four_straight: run == 4,
        }
    }
}

/// Public node determines the player and the betting history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Observation {
    /// One of the 169 [class_index] cells, shared by suit relabelings.
    pub class: u8,
    /// Always absent preflop.
    pub flop: Option<Feature>,
}

impl Observation {
    /// Inspect a decision using only the cards visible to that seat.
    pub fn from_cards(hand: [Card; 2], flop: Option<[Card; 3]>) -> Option<Self> {
        let mut seen = 0u64;
        for c in hand.into_iter().chain(flop.into_iter().flatten()) {
            if c >= 52 || seen & (1u64 << c) != 0 {
                return None;
            }
            seen |= 1u64 << c;
        }
        Some(Self::known(hand, flop))
    }

    fn known(hand: [Card; 2], flop: Option<[Card; 3]>) -> Self {
        let combo = chop_solver::equity::combo_index(hand[0], hand[1]);
        Self {
            class: class_index(combo).unwrap() as u8,
            flop: flop.map(|cards| Feature::of(hand, cards)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deal {
    hands: [[Card; 2]; 6],
    board: [Card; 5],
}

impl Deal {
    /// Seeded offline draw by index. Each deck prefix is sampled uniformly
    /// without replacement. Never use this stream for live dealing.
    pub fn draw(seed: u64, proposal: u64) -> Result<Self, &'static str> {
        let deck = Sampler::uniform::<17>(seed, proposal)?;
        Ok(Self {
            hands: std::array::from_fn(|i| [deck[2 * i], deck[2 * i + 1]]),
            board: deck[12..].try_into().unwrap(),
        })
    }

    /// Physical input for replay, in UTG, HJ, CO, BTN, SB, BB order.
    pub fn new(hands: [[Card; 2]; 6], board: [Card; 5]) -> Result<Self, &'static str> {
        let mut seen = 0u64;
        for card in hands.into_iter().flatten().chain(board) {
            if card >= 52 || seen & (1u64 << card) != 0 {
                return Err("use 17 distinct cards from the deck");
            }
            seen |= 1u64 << card;
        }
        Ok(Self { hands, board })
    }

    pub fn hands(&self) -> &[[Card; 2]; 6] {
        &self.hands
    }

    pub fn board(&self) -> &[Card; 5] {
        &self.board
    }

    /// Only the button and blinds make decisions, only preflop and on the flop.
    pub fn observe(&self, seat: usize, street: Street) -> Option<Observation> {
        if !(3..6).contains(&seat) {
            return None;
        }
        let flop = match street {
            Street::Preflop => None,
            Street::Flop => Some(self.board[..3].try_into().unwrap()),
            _ => return None,
        };
        Some(Observation::known(self.hands[seat], flop))
    }

    /// Terminal-only strengths for [super::streets::Node::settle]. The three
    /// fixed folds have dummy values. Higher wins and equal values tie among
    /// the three remaining hands, including when one later folds.
    pub fn ranks(&self) -> [u8; 6] {
        let mut result = [0; 6];
        result[3..].copy_from_slice(Sample::score(self.board, &self.hands[3..]).ranks());
        result
    }
}
