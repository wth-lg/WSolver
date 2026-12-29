//! Compare a single opening size in otherwise identical heads-up PLO4 games.
//! Use seat OOP at the root or IP after a check. Both players can adapt from
//! the start, including before IP reaches the decision.

mod trials;
mod values;
pub use trials::{Measurement, Options, Report, Row};
pub use values::{Interval, Verdict};

use super::deals::Seat;
use crate::pot_limit::{Game, Menu, Street};
use std::collections::BTreeMap;

/// Number of requested percentages in addition to the existing menu.
pub const MAX_REQUESTS: usize = 8;

/// One distinct legal option, shared by any requests that round or cap
/// to the same bet. The first percentage is the one used in the game.
#[derive(Debug)]
pub struct Candidate {
    /// Zero for the check-only reference.
    pub chips: u32,
    /// Empty for check only. The original percentage takes precedence.
    pub percentages: Vec<u8>,
    pub game: Game,
}

/// Check only, followed by distinct bets in ascending chip order.
#[derive(Debug)]
pub struct Openings {
    seat: Seat,
    candidates: Vec<Candidate>,
    current: usize,
    omitted: Vec<u8>,
}

fn opening(game: &mut Game, seat: Seat) -> &mut Menu {
    let round = match game.start {
        Street::Flop => &mut game.flop,
        Street::Turn => &mut game.turn,
        Street::River => &mut game.river,
    };
    &mut round.open[seat as usize]
}

impl Openings {
    /// Keep every other menu. The chosen player starts with check only or
    /// one percentage. A short all-in is legal even below the minimum.
    pub fn new(game: &Game, seat: Seat, requests: &[u8]) -> Result<Self, &'static str> {
        if !(1..=MAX_REQUESTS).contains(&requests.len()) {
            return Err("choose one to eight test sizes");
        }
        let mut template = game.clone();
        let current = opening(&mut template, seat);
        if current.all_in || current.percent.len() > 1 {
            return Err("start with one percentage or check only for this opening");
        }
        let original = current.percent.pop();
        let mut groups = BTreeMap::<u32, Vec<u8>>::new();
        groups.insert(0, Vec::new());
        let mut omitted = Vec::new();
        for pct in original.into_iter().chain(requests.iter().copied()) {
            let group = match game.opening_bet(seat as usize, pct)? {
                Some(amount) => groups.entry(amount).or_default(),
                None if Some(pct) == original => return Err("current bet is below the minimum"),
                None => &mut omitted,
            };
            if !group.contains(&pct) {
                group.push(pct);
            }
        }
        let mut current = 0;
        let mut candidates = Vec::with_capacity(groups.len());
        for (chips, percentages) in groups {
            let mut game = template.clone();
            if let Some(&pct) = percentages.first() {
                opening(&mut game, seat).percent.push(pct);
                if Some(pct) == original {
                    current = candidates.len();
                }
            }
            candidates.push(Candidate {
                chips,
                percentages,
                game,
            });
        }
        Ok(Self {
            seat,
            candidates,
            current,
            omitted,
        })
    }

    pub fn seat(&self) -> Seat {
        self.seat
    }

    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }

    /// Index of the input game in [Self::candidates].
    pub fn current(&self) -> usize {
        self.current
    }

    /// Requested percentages which round to zero or fail the minimum.
    pub fn omitted(&self) -> &[u8] {
        &self.omitted
    }
}
