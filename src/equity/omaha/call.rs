//! Price a river call against a four-card Omaha high range *after* its bet.
//! Both seats cover the wager. Folding is worth zero from the decision.
//! There is no rake or raise. This compares payoffs, without solving a game.

mod detail;
mod range;

pub use detail::{Detail, Opponent, ResultForCaller};

use super::sweep::{self, Ranked};
use super::{Combo, Outcome, mask, ranks::RiverRanks, select};
use chop_solver::cards::{Card, parse_board};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// A matched wager into the pot before the bet. Amounts use one chip unit.
#[derive(Clone, Copy, Debug)]
pub struct Price {
    bet: f64,
    pot_if_called: f64,
}

impl Price {
    pub fn new(pot: f64, bet: f64) -> Result<Self, String> {
        if !(pot.is_normal() && pot > 0. && pot <= f64::MAX / 4.) {
            return Err("Enter a positive starting pot.".into());
        }
        if !(bet.is_normal() && bet > 0. && bet <= pot && (bet / pot).is_normal()) {
            return Err("Bet must be positive and at most the starting pot.".into());
        }
        Ok(Self {
            bet,
            pot_if_called: pot + 2. * bet,
        })
    }

    /// The amount the caller needs to put in.
    pub fn bet(self) -> f64 {
        self.bet
    }

    pub fn break_even(self) -> f64 {
        self.bet / self.pot_if_called
    }

    pub fn pot_if_called(self) -> f64 {
        self.pot_if_called
    }

    /// Additional EV of calling, relative to folding. A tie returns half the pot.
    pub fn value(self, outcome: Outcome) -> f64 {
        outcome.equity().mul_add(self.pot_if_called, -self.bet)
    }
}

#[derive(Debug)]
pub struct Row {
    pub hand: Combo,
    /// Sum of betting frequencies compatible with this holding.
    pub mass: f64,
    /// Conditional on these four cards. None if they block the entire range.
    pub outcome: Option<Outcome>,
}

#[derive(Debug)]
pub struct Chart {
    pub board: [Card; 5],
    /// Every live hero holding, strongest showdown equity first. Blocked rows last.
    pub rows: Vec<Row>,
    /// Distinct opponent holdings after removing board collisions.
    pub opponents: usize,
    bets: Vec<Ranked>,
}

impl Chart {
    /// Original board-legal betting hands in card order. No outcome or
    /// ranking information for the current caller is exposed.
    pub fn betting_hands(&self) -> Vec<Combo> {
        let mut hands: Vec<_> = self.bets.iter().map(|r| r.hand).collect();
        hands.sort_unstable_by_key(|h| h.cards);
        hands
    }
}

fn direct(hero: &[Ranked], bets: &[Ranked], stop: &AtomicBool) -> Option<Vec<Outcome>> {
    hero.par_iter()
        .map(|a| {
            let mut out = Outcome::default();
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            for b in bets {
                if a.held & b.held == 0 {
                    let dst = match a.rank.cmp(&b.rank) {
                        std::cmp::Ordering::Greater => &mut out.win,
                        std::cmp::Ordering::Equal => &mut out.tie,
                        std::cmp::Ordering::Less => &mut out.loss,
                    };
                    *dst += b.hand.weight;
                }
            }
            Some(out)
        })
        .collect()
}

/// Compare two ranges, hero first. Each can be an explicit list of weighted
/// holdings or a single uniform pattern. `*` gives all hands off the board,
/// `AcAd*` every hand with those two cards. Up to three cards may be fixed.
/// This treats each completion equally, even for the betting range.
/// Board and range text accept suit symbols and 10 for a ten. Hero weights do not
/// affect conditional EV once a holding is known. Returns None on cancellation.
/// Use a new [Price] to change the wager without rebuilding this chart.
pub fn chart(
    board: &str,
    ranges: [&str; 2],
    threads: usize,
    stop: &AtomicBool,
) -> Result<Option<Chart>, String> {
    if board.len() + ranges[0].len() + ranges[1].len() > crate::MAX_INPUT_BYTES {
        return Err("Omaha call input exceeds 1 MiB.".into());
    }
    if stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let board: [Card; 5] = parse_board(&range::cards(board))?
        .try_into()
        .map_err(|_| "Enter all five board cards to price a river call.")?;
    let dead = mask(&board);
    let read = |text, seat| -> Result<Vec<Combo>, String> {
        let hands = range::live(text, dead).map_err(|e| format!("{seat} range · {e}"))?;
        if hands.is_empty() {
            return Err(format!("{seat} range has no hands clear of the board."));
        }
        Ok(hands)
    };
    let hero = read(ranges[0], "Your")?;
    if stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let bets = read(ranges[1], "Betting")?;
    let opponents = bets.len();
    let pool = crate::pool(threads, &mut None)?;
    let chart = pool.install(move || {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let table = (hero.len() + bets.len() >= 384).then(|| RiverRanks::new(&board));
        let rank = |hands: Vec<Combo>| -> Vec<Ranked> {
            hands
                .into_par_iter()
                .map(|hand| Ranked {
                    held: mask(&hand.cards),
                    rank: match &table {
                        Some(t) => t.score(hand.cards),
                        None => select(&board, hand.cards).0,
                    },
                    hand,
                })
                .collect()
        };
        let mut hero = rank(hero);
        let mut bets = rank(bets);
        // A small or very narrow range rarely pays for sorting and two
        // subset tables. Keep that direct scan within the equity work limit.
        let pairs = hero.len().saturating_mul(bets.len());
        let small = pairs <= 96 * 96
            || (hero.len().min(bets.len()) <= 32
                && pairs <= super::Options::default().max_evaluations);
        let counts = if small {
            direct(&hero, &bets, stop)?
        } else {
            rayon::join(|| sweep::sort(&mut hero), || sweep::sort(&mut bets));
            let mut out = vec![Outcome::default(); hero.len()];
            sweep::Scratch::default().count(
                &hero,
                &bets,
                |i| bets[i].hand.weight,
                &mut out,
                stop,
            )?;
            out
        };
        let mut rows: Vec<_> = hero
            .into_iter()
            .zip(counts)
            .map(|(h, out)| {
                let mass = out.total();
                Row {
                    hand: h.hand,
                    mass,
                    outcome: (mass > 0.).then(|| out.normalized()),
                }
            })
            .collect();
        let equity = |r: &Row| r.outcome.map_or(-1., |o| o.equity());
        rows.par_sort_unstable_by(|a, b| {
            equity(b)
                .total_cmp(&equity(a))
                .then_with(|| a.hand.cards.cmp(&b.hand.cards))
        });
        Some(Chart {
            board,
            rows,
            opponents,
            bets,
        })
    });
    if stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if chart.as_ref().is_some_and(|c| c.rows[0].outcome.is_none()) {
        return Err("Every hand blocks every bettor. Change one range.".into());
    }
    Ok(chart)
}
