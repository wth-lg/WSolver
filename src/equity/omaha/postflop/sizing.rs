//! Compare opening options in otherwise identical heads-up PLO4 games.
//! Use seat OOP at the root or IP after a check. Both players can adapt from
//! the start, including before IP reaches the decision.

mod subsets;
mod summary;
mod trials;
mod values;
pub use summary::SizeChoice;
pub use trials::{Measurement, Options, Report, Row};
pub use values::{Interval, Verdict};

use super::deals::Seat;
use crate::pot_limit::{Game, Menu, Street};
use std::collections::BTreeMap;

/// Number of requested percentages in addition to the existing menu.
pub const MAX_REQUESTS: usize = 8;

/// One game. Requests that round or cap to the same price share a row.
#[derive(Debug)]
pub struct Candidate {
    /// Distinct chip amounts available alongside a check, in ascending order.
    pub amounts: Vec<u32>,
    /// Largest bet in chips, or zero for the check-only reference.
    pub chips: u32,
    /// For a single bet, its percentage and any equivalent requests. For
    /// the original joint menu, preserve the user's list. Other joint
    /// menus use one representative per price. Empty for check only.
    pub percentages: Vec<u8>,
    pub game: Game,
}

/// Check only, then individual bets by price and any joint menus.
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
        Self::build(game, seat, requests, false)
    }

    /// Compare the supplied opening against each of its component bets
    /// and any other requested sizes. Keep every other decision unchanged.
    /// If all current sizes cost the same, reuse that single-price row.
    pub fn including_menu(game: &Game, seat: Seat, requests: &[u8]) -> Result<Self, &'static str> {
        Self::build(game, seat, requests, true)
    }

    fn build(
        game: &Game,
        seat: Seat,
        requests: &[u8],
        multiple: bool,
    ) -> Result<Self, &'static str> {
        if !(1..=MAX_REQUESTS).contains(&requests.len()) {
            return Err("choose one to eight test sizes");
        }
        let mut template = game.clone();
        let current = opening(&mut template, seat);
        if multiple && current.all_in {
            return Err("choose explicit percentages for the opening menu");
        }
        if current.all_in || (!multiple && current.percent.len() > 1) {
            return Err("start with one percentage or check only for this opening");
        }
        let original = std::mem::take(&mut current.percent);
        let mut groups = BTreeMap::<u32, Vec<u8>>::new();
        groups.insert(0, Vec::new());
        let mut omitted = Vec::new();
        for &pct in original.iter().chain(requests) {
            let group = match game.opening_bet(seat as usize, pct)? {
                Some(amount) => groups.entry(amount).or_default(),
                None if original.contains(&pct) => return Err("current bet is below the minimum"),
                None => &mut omitted,
            };
            if !group.contains(&pct) {
                group.push(pct);
            }
        }
        let amounts = groups
            .iter()
            .filter(|(_, p)| p.iter().any(|n| original.contains(n)))
            .map(|(&n, _)| n)
            .collect::<Vec<_>>();
        let mut current = 0;
        let mut candidates = Vec::with_capacity(groups.len() + usize::from(amounts.len() > 1));
        for (chips, percentages) in groups {
            let variant = if amounts == [chips] {
                current = candidates.len();
                game.clone()
            } else {
                let mut variant = template.clone();
                if let Some(&pct) = percentages.first() {
                    opening(&mut variant, seat).percent.push(pct);
                }
                variant
            };
            candidates.push(Candidate {
                amounts: if chips == 0 { vec![] } else { vec![chips] },
                chips,
                percentages,
                game: variant,
            });
        }
        if amounts.len() > 1 {
            current = candidates.len();
            candidates.push(Candidate {
                chips: *amounts.last().unwrap(),
                amounts,
                percentages: original,
                game: game.clone(),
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
