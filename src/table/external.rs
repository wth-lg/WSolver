//! Preflop betting paths generated on demand. A position holds the public
//! action history and state. No private cards or future boards are visible.

pub mod board;
mod profile;
mod study;
pub use profile::{
    Assignment, Challenge, Chart, Class, ClassPrice, Dealing, Deals, Decision, Direct, Draws,
    Estimate, Options, Payoff, Plan, Pricing, Profile, Progress, Reach, Refit, Review, Route, Rule,
    Scenario, Schedule, Signal, Stage, Step, TestedHand, Values, train, train_with_progress,
};
pub use study::Study;
mod trace;
pub use trace::{Trace, Visit};

use super::{Action, Game, MAX_RAISES, MAX_SEATS, Pots, Settlement, State};

// One sentinel, three bits per action (up to seven children), with the
// high byte reserved for a private class when looking up a strategy.
const _: () = assert!(3 * MAX_SEATS * (MAX_RAISES + 1) < 248);

/// Distinct action histories within a single game have distinct keys.
/// Interpret a key only under the same game, stacks and menu ordering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct History([u64; 4]);

impl History {
    fn child(self, branch: usize) -> Self {
        let [a, b, c, d] = self.0;
        debug_assert!(branch < 8 && d >> 53 == 0);
        Self([
            (a << 3) | branch as u64,
            (b << 3) | (a >> 61),
            (c << 3) | (b >> 61),
            (d << 3) | (c >> 61),
        ])
    }
}

/// A cheap, immutable cursor. Copy the current position to try another line.
#[derive(Clone, Copy, Debug)]
pub struct Position<'a> {
    game: &'a Game,
    state: State,
    history: History,
}

impl<'a> Position<'a> {
    pub fn new(game: &'a Game) -> Result<Self, &'static str> {
        Ok(Self {
            game,
            state: game.initial()?,
            history: History([1, 0, 0, 0]),
        })
    }

    pub fn history(self) -> History {
        self.history
    }

    pub fn actor(self) -> Option<usize> {
        self.state.actor.map(usize::from)
    }

    /// Voluntary chips and blinds already in, including folded seats.
    /// The common ante is separate.
    pub fn bets(&self) -> &[u32] {
        &self.state.bets[..self.game.stacks.len()]
    }

    pub fn live_mask(self) -> u16 {
        self.state.live
    }

    /// The same order as [super::Node::choices]. At a terminal this
    /// iterator is empty. Compute only children actually requested.
    pub fn choices(self) -> impl Iterator<Item = (Action, Self)> + 'a {
        let game = self.game;
        self.actor().into_iter().flat_map(move |seat| {
            self.state
                .children(game, seat, &game.raises, |s| game.stacks[s] - game.ante)
                .enumerate()
                .map(move |(branch, state)| {
                    (
                        state.incoming.unwrap(),
                        Self {
                            game,
                            state,
                            history: self.history.child(branch),
                        },
                    )
                })
        })
    }

    pub fn play(self, seat: usize, action: Action) -> Result<Self, &'static str> {
        if self.actor() != Some(seat) {
            return Err("seat is not next to act");
        }
        self.choices()
            .find(|&(a, _)| a == action)
            .map(|(_, p)| p)
            .ok_or("action unavailable at this node")
    }

    pub fn pots(self) -> Option<Pots> {
        Pots::at(&self.state, self.bets(), self.game.ante, 0)
    }

    /// Net payoff of one seat, including all antes and blinds. Equal
    /// live contributions with an outright winner need just one pot.
    /// Delegate all other live cases to the full distribution.
    pub fn net(self, seat: usize, ranks: &[u8]) -> Result<i64, &'static str> {
        let bets = self.bets();
        if self.actor().is_some() || ranks.len() != bets.len() || seat >= bets.len() {
            return Err("Choose a seat and give one rank per player at showdown.");
        }
        let paid = bets[seat];
        let loss = -i64::from(paid + self.game.ante);
        if self.live_mask() & (1 << seat) == 0 {
            return Ok(loss);
        }
        let mut won = i64::from(self.game.ante) * (bets.len() as i64 - 1);
        let mut other = self.live_mask() & !(1 << seat);
        while other != 0 {
            let i = other.trailing_zeros() as usize;
            // This stronger hand can contest every chip we paid.
            if ranks[i] > ranks[seat] && bets[i] >= paid {
                return Ok(loss);
            }
            if bets[i] != paid || ranks[i] == ranks[seat] {
                return Ok(self.settle(ranks)?.net[seat]);
            }
            other &= other - 1;
        }
        for (i, &b) in bets.iter().enumerate() {
            if b > paid {
                return Ok(self.settle(ranks)?.net[seat]);
            }
            if i != seat {
                won += i64::from(b);
            }
        }
        Ok(won)
    }

    /// Higher ranks win. Use one strength per seat, including folds.
    pub fn settle<T: Ord>(self, ranks: &[T]) -> Result<Settlement, &'static str> {
        Settlement::from_bets(
            &self.state,
            self.bets(),
            self.game.ante,
            0,
            self.game.button,
            ranks,
        )
    }
}
