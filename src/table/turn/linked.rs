use super::Plan;
use super::{AtomicBool, Card, Chance, Chips, ThreadPool};
use crate::table::streets::{Level, Sizes};
use crate::table::{external::board::Board, streets::Street};
use std::sync::Arc;

/// A turn reached through preflop and flop play. The two players are
/// always in betting order. The board still owns all private reaches.
pub struct Linked<'a> {
    source: &'a Board,
    cards: [Card; 4],
    seats: [usize; 2],
    chips: Chips,
}

impl Board {
    /// Check whether the remaining two rounds can be solved together.
    /// No hands or public actions are expanded during this check.
    pub fn joint_turn(&self) -> Result<Linked<'_>, &'static str> {
        let cards = self
            .cards()
            .try_into()
            .map_err(|_| "Choose the fourth board card first.")?;
        let game = self.line().game();
        if game.stacks.len() > 6 {
            return Err("Joint turn study supports up to six original players.");
        }
        let root = self.tree().root();
        if root.street() != Street::Turn || root.bets().iter().any(|&b| b != 0) {
            return Err("Start at the beginning of turn betting.");
        }
        let live = root.live_mask();
        if live.count_ones() != 2 {
            return Err("Exactly two players must remain in the hand, including any all-ins.");
        }
        let first = root
            .actor()
            .ok_or("Both players need chips to bet on the turn.")?;
        let last = (live & !(1 << first)).trailing_zeros() as usize;
        let seats = [first, last];
        let paid = seats.map(|s| root.committed()[s]);
        let left = seats.map(|s| game.stacks[s] - root.committed()[s]);
        if left.contains(&0) || paid[0] != paid[1] || root.committed().iter().any(|&v| v > paid[0])
        {
            return Err("Both players must cover the entire pot and have chips left.");
        }
        let pot = root
            .committed()
            .iter()
            .try_fold(0u32, |a, &b| a.checked_add(b))
            .ok_or("The turn pot exceeds the supported chip count.")?;
        let chips = Chips {
            pot,
            paid,
            left,
            blind: game.big_blind,
        };
        Ok(Linked {
            source: self,
            cards,
            seats,
            chips,
        })
    }
}

impl Linked<'_> {
    pub fn seats(&self) -> [usize; 2] {
        self.seats
    }
    pub fn chips(&self) -> Chips {
        self.chips
    }

    /// Apply all actual earlier actions, including folds. The likelihoods
    /// are conditional on fixed earlier policies, which may be sampled.
    pub fn chance(
        &self,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Chance>, &'static str> {
        let line = self.source.line();
        let ranges: Vec<_> = (0..line.game().stacks.len())
            .map(|s| line.weights(s).unwrap())
            .collect();
        Chance::with_ranges(self.cards, self.seats, &ranges, pool, stop)
    }

    /// Set river choices by original seat number, just as for the
    /// flop and turn. Empty levels mean no further betting.
    pub fn sizes(&self, river: Vec<Level>) -> Result<Sizes, &'static str> {
        Sizes {
            turn: self.source.sizes().turn.clone(),
            river,
            ..Sizes::default()
        }
        .last_two(self.source.line().game().stacks.len(), self.seats)
    }

    /// Build both streets without sampling the river or either live hand.
    /// The limit covers the joint card matrices, separate from training.
    pub fn plan(
        &self,
        river: Vec<Level>,
        matrix_limit: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Plan>, &'static str> {
        let sizes = self.sizes(river)?;
        let Some(chance) = self.chance(pool, stop)? else {
            return Ok(None);
        };
        let Some(cards) = chance.runouts(matrix_limit, pool, stop)? else {
            return Ok(None);
        };
        Plan::new(Arc::new(cards), self.chips, &sizes).map(Some)
    }
}
