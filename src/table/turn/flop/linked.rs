use super::Deal;
use crate::table::{
    external::board::Board,
    streets::{Level, Sizes, Street},
    turn::Chips,
};

/// Starting cards, ranges and chips from a completed preflop line.
/// There are no recorded flop choices or future board cards.
pub struct Linked {
    deal: Deal,
    chips: Chips,
    flop: Vec<Level>,
}

impl Board {
    pub fn joint_flop(&self) -> Result<Linked, &'static str> {
        let cards = self
            .cards()
            .try_into()
            .map_err(|_| "Choose exactly three flop cards.")?;
        let root = self.tree().root();
        if root.street() != Street::Flop || root.bets().iter().any(|&x| x != 0) {
            return Err("Start before the first flop bet.");
        }
        let (seats, chips) = self.live_pair()?;
        let line = self.line();
        let ranges: Vec<_> = (0..line.game().stacks.len())
            .map(|i| line.weights(i).unwrap())
            .collect();
        let deal = Deal::new(cards, seats, &ranges)?;
        Ok(Linked {
            deal,
            chips,
            flop: self.sizes().flop.clone(),
        })
    }
}

impl Linked {
    pub fn deal(&self) -> &Deal {
        &self.deal
    }
    pub fn chips(&self) -> Chips {
        self.chips
    }
    pub fn players(&self) -> usize {
        self.deal.rows.len()
    }

    /// Original seat overrides must be translated on all three streets.
    pub fn sizes(&self, turn: Vec<Level>, river: Vec<Level>) -> Result<Sizes, &'static str> {
        Sizes {
            flop: self.flop.clone(),
            turn,
            river,
        }
        .for_pair(self.players(), self.deal.seats)
    }
}
