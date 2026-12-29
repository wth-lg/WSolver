//! Hand groups use only visible cards. A player can inspect several
//! characteristics together without training a new strategy.
use super::Row;
use crate::equity::omaha::{Category, mask};
use chop_solver::cards::{Card, rank};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadeHand {
    StraightFlush,
    Quads,
    FullHouse,
    Flush,
    Straight,
    Set,
    Trips,
    TwoPair,
    Pair,
    HighCard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// These first four groups partition the range.
    StraightOnly,
    FlushOnly,
    Both,
    Neither,
    /// The remaining filters overlap those groups.
    Straight,
    Flush,
    NineOrMoreStraight,
    ToBoardBest,
}

/// Mutually exclusive. A hand that already cannot be beaten is always
/// in the first two groups. Removal alone does not say who is ahead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    BoardBest,
    /// Below the absolute best, but the holder's own cards prevent any loss.
    Protected,
    /// The next three groups can be beaten. They count removal of two-card
    /// ways to make the absolute best hand on this board.
    BlocksAll,
    BlocksSome,
    BlocksNone,
}

impl Row {
    pub fn made_hand(&self) -> MadeHand {
        let best = self.made.best;
        match best.category {
            Category::StraightFlush => MadeHand::StraightFlush,
            Category::FourOfAKind => MadeHand::Quads,
            Category::FullHouse => MadeHand::FullHouse,
            Category::Flush => MadeHand::Flush,
            Category::Straight => MadeHand::Straight,
            Category::ThreeOfAKind if rank(best.hole[0]) == rank(best.hole[1]) => MadeHand::Set,
            Category::ThreeOfAKind => MadeHand::Trips,
            Category::TwoPair => MadeHand::TwoPair,
            Category::OnePair => MadeHand::Pair,
            Category::HighCard => MadeHand::HighCard,
        }
    }

    pub fn strength(&self) -> Strength {
        let m = &self.made;
        if m.nuts {
            Strength::BoardBest
        } else if m.unbeaten() {
            Strength::Protected
        } else if m.blocked == m.top_pairs {
            Strength::BlocksAll
        } else if m.blocked > 0 {
            Strength::BlocksSome
        } else {
            Strength::BlocksNone
        }
    }

    pub fn has_draw(&self, draw: Draw) -> bool {
        let d = self.draws;
        let (s, f) = (d.straight != 0, d.flush != 0);
        match draw {
            Draw::StraightOnly => s && !f,
            Draw::FlushOnly => f && !s,
            Draw::Both => s && f,
            Draw::Neither => !s && !f,
            Draw::Straight => s,
            Draw::Flush => f,
            Draw::NineOrMoreStraight => d.straight.count_ones() >= 9,
            Draw::ToBoardBest => d.nut_straight | d.nut_flush != 0,
        }
    }
}

/// All active criteria must match. `None` leaves a dimension unrestricted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub made: Option<MadeHand>,
    pub draw: Option<Draw>,
    pub strength: Option<Strength>,
    required: u64,
}

impl Filter {
    /// Require all of these cards in any order. An empty slice clears the selection.
    pub fn require(&mut self, cards: &[Card]) -> Result<(), &'static str> {
        if cards.len() > 4
            || cards.iter().any(|&c| c >= 52)
            || mask(cards).count_ones() as usize != cards.len()
        {
            return Err("Choose up to four different private cards.");
        }
        self.required = mask(cards);
        Ok(())
    }

    pub fn matches(&self, row: &Row) -> bool {
        self.made.is_none_or(|m| row.made_hand() == m)
            && self.draw.is_none_or(|d| row.has_draw(d))
            && self.strength.is_none_or(|s| row.strength() == s)
            && (self.required == 0 || mask(&row.cards) & self.required == self.required)
    }
}
