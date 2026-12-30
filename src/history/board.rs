//! Public cards through one street. A later street can have a different texture.
use chop_solver::cards::{parse_card, rank, suit};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum Ranks {
    Distinct,
    Pairs,
    Trips,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum Suits {
    Distinct,
    Two,
    Three,
    FourPlus,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum High {
    Ace,
    King,
    Queen,
    Jack,
    Ten,
    NineOrLower,
}

pub(crate) struct Board {
    pub counts: [u8; 13],
    pub present: u64,
    pub ranks: Ranks,
    pub suits: Suits,
    pub high: High,
}

impl Board {
    pub fn read(cards: &[String]) -> Option<Self> {
        if !(3..=5).contains(&cards.len()) {
            return None;
        }
        let mut counts = [0u8; 13];
        let mut suits = [0u8; 4];
        let mut present = 0;
        let mut highest = 0;
        for name in cards {
            let c = parse_card(name).ok()?;
            let bit = 1u64 << c;
            if present & bit != 0 {
                return None;
            }
            present |= bit;
            highest = highest.max(rank(c));
            counts[rank(c) as usize] += 1;
            suits[suit(c) as usize] += 1;
        }
        Some(Self {
            counts,
            present,
            ranks: match counts.into_iter().max()? {
                1 => Ranks::Distinct,
                2 => Ranks::Pairs,
                _ => Ranks::Trips,
            },
            suits: match suits.into_iter().max()? {
                1 => Suits::Distinct,
                2 => Suits::Two,
                3 => Suits::Three,
                _ => Suits::FourPlus,
            },
            high: match highest {
                12 => High::Ace,
                11 => High::King,
                10 => High::Queen,
                9 => High::Jack,
                8 => High::Ten,
                _ => High::NineOrLower,
            },
        })
    }
}
