//! Heads-up turn and river after a two- to six-handed start. Keep the
//! earlier profile fixed, including the reach of each player who folded.

mod checkdown;
pub mod flop;
mod linked;
pub use linked::{Linked, Prepared};
mod quote;
mod report;
pub use quote::{Price, Reading};
pub use report::{Breakdown, RiverReport, RiverRow};
mod inspect;
pub use inspect::{Decision, Offer, Pair};
mod saved;
pub use saved::{RiverBets, TurnStudy};
mod trial;
pub use trial::{MethodScore, Trial};
mod train;
pub use train::{Options, Progress, Solution};
mod sweep;
pub use sweep::{Engine, Evaluation, Values};
mod plan;
mod prices;
mod ranked;
pub use plan::{Chips, Cost, Plan};
const RIVERS: usize = 52 - 4;
mod runouts;
pub use runouts::Runouts;

use super::{
    deals::bunching::{Removal, TwoFolds},
    sampled::six::flop::Flop,
};
use chop_solver::{cards::Card, equity::combo_cards};
use rayon::ThreadPool;
use std::sync::atomic::{AtomicBool, Ordering};

/// A private hand in one player's range, ordered by physical pair ID.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub combo: u16,
    /// Initial mass including the other players' card removal.
    pub probability: f64,
    weight: f64,
    cards: [Card; 2],
}

impl Hand {
    fn together(&self, other: &Self) -> Option<[Card; 4]> {
        let [a, b] = self.cards;
        let [c, d] = other.cards;
        if a == c || a == d || b == c || b == d {
            None
        } else {
            Some([a, b, c, d])
        }
    }
}

fn range(board: [Card; 4], row: &[f64]) -> Result<Vec<Hand>, &'static str> {
    if row.len() != 1326 || row.iter().any(|&p| !p.is_finite() || p < 0.) {
        return Err("Use 1,326 finite nonnegative weights per live seat.");
    }
    let mut result = Vec::with_capacity(1128);
    let mut sum = 0.;
    for (i, &weight) in row.iter().enumerate() {
        if weight == 0. {
            continue;
        }
        let cards = combo_cards(i);
        if cards.iter().any(|c| board.contains(c)) {
            continue;
        }
        result.push(Hand {
            combo: i as u16,
            probability: 0.,
            weight,
            cards,
        });
        sum += weight;
    }
    if !sum.is_normal() {
        return Err("A live range has no usable hands off this board.");
    }
    for h in &mut result {
        h.weight /= sum;
        if !h.weight.is_normal() {
            return Err("A live hand is too small to represent.");
        }
    }
    Ok(result)
}

// The only callers supply distinct cards outside the board.
enum Folded {
    None([Card; 4]),
    Four(std::sync::Arc<Removal>),
}
impl Folded {
    fn free(&self, cards: &[Card]) -> Result<f64, &'static str> {
        match self {
            Self::None(_) => Ok(1.),
            Self::Four(r) => r.free(cards),
        }
    }

    fn count_left(&self) -> f64 {
        match self {
            Self::None(_) => 44.,
            Self::Four(_) => 36.,
        }
    }

    fn rivers(&self, hands: [Card; 4]) -> Result<[f64; 52], &'static str> {
        match self {
            Self::Four(r) => r.rivers(hands),
            Self::None(board) => Ok(std::array::from_fn(|i| {
                if board.contains(&(i as Card)) || hands.contains(&(i as Card)) {
                    0.
                } else {
                    1. / 44.
                }
            })),
        }
    }
}

/// Both live hands are coupled by their own blockers and any folded
/// cards. Multiplying two marginal probabilities would lose this dependence.
pub struct Chance {
    players: usize,
    board: [Card; 4],
    seats: [usize; 2],
    hands: [Vec<Hand>; 2],
    folded: Folded,
    total: f64,
    compatible: f64,
    fallback: [u16; 6],
}

impl Chance {
    /// `seats` is [first to act, last to act]. The six rows use table
    /// order. Each weight is that seat's own reach before card removal.
    pub fn new(
        board: [Card; 4],
        seats: [usize; 2],
        ranges: [&[f64]; 6],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Self>, &'static str> {
        Self::with_ranges(board, seats, &ranges, pool, stop)
    }

    /// Two to six table-order ranges, including every earlier fold.
    /// The live seats are in betting order. Use each player's own reach
    /// before removing cards held by other players.
    pub fn with_ranges(
        board: [Card; 4],
        seats: [usize; 2],
        ranges: &[&[f64]],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Self>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let [a, b] = seats;
        if !(2..=6).contains(&ranges.len()) || a >= ranges.len() || b >= ranges.len() || a == b {
            return Err("Choose two different live seats at a table with two to six players.");
        }
        if board
            .iter()
            .enumerate()
            .any(|(i, c)| *c >= 52 || board[..i].contains(c))
        {
            return Err("Use four different turn board cards.");
        }
        let mut left = range(board, ranges[a])?;
        let mut right = range(board, ranges[b])?;
        let (folded, fold_mass) = if ranges.len() == 2 {
            (Folded::None(board), 1.)
        } else {
            // With fewer than four folds each legal deal (including
            // its river) has the same number of uniform completions.
            // Summing them out cancels this factor on normalization.
            static UNIFORM: [f64; 1326] = [1.; 1326];
            let mut others = (0..ranges.len())
                .filter(|i| !seats.contains(i))
                .map(|i| ranges[i]);
            let mut next = || others.next().unwrap_or(&UNIFORM);
            let mut two = || TwoFolds::new(board, [next(), next()]);
            let Some(four) = two()?.combine(&two()?, pool, stop)? else {
                return Ok(None);
            };
            let mass = four.compatible();
            let Some(r) = four.removal(stop)? else {
                return Ok(None);
            };
            // Given disjoint real hands, each extra uniform seat can use
            // any of the remaining pairs out of all pairs off the board.
            let padding = (ranges.len()..6)
                .map(|i| {
                    let free = 48 - 2 * i;
                    (free * (free - 1)) as f64 / (48. * 47.)
                })
                .product::<f64>();
            (Folded::Four(std::sync::Arc::new(r)), mass / padding)
        };
        let mut total = 0.;
        for x in &mut left {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            for y in &mut right {
                if let Some(cards) = x.together(y) {
                    let p = x.weight * y.weight * folded.free(&cards)?;
                    x.probability += p;
                    y.probability += p;
                }
            }
            total += x.probability;
        }
        if !(1e-10..=1. + 1e-9).contains(&total) {
            return Err("Too few compatible deals after applying the ranges.");
        }
        let mut hands = [left, right];
        for row in &mut hands {
            row.retain(|h| h.probability > 0.);
            for h in row {
                h.probability /= total;
            }
        }
        Ok(Some(Self {
            players: ranges.len(),
            board,
            seats,
            hands,
            folded,
            total,
            compatible: (total * fold_mass).min(1.),
            fallback: [0; 6],
        }))
    }

    /// Use every observed preflop and flop action. The earlier profile
    /// may be sampled. This calculation conditions on its actual weights.
    pub fn from_line(
        line: &Flop,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Self>, &'static str> {
        let board = line
            .community()
            .try_into()
            .map_err(|_| "Choose a turn with four public cards.")?;
        if line.live_mask().count_ones() != 2 {
            return Err("This turn needs two players still in the hand.");
        }
        let first = line.first();
        let other = (line.live_mask() & !(1 << first)).trailing_zeros() as usize;
        let mut fallback = [0; 6];
        let rows: [Vec<f64>; 6] = std::array::from_fn(|s| {
            (0..1326)
                .map(|id| {
                    let Some(p) = line.prior(s, id) else {
                        return 0.;
                    };
                    fallback[s] += u16::from(p.fallback && p.likelihood > 0.);
                    p.likelihood
                })
                .collect()
        });
        let Some(mut chance) = Self::new(
            board,
            [first, other],
            rows.each_ref().map(Vec::as_slice),
            pool,
            stop,
        )?
        else {
            return Ok(None);
        };
        chance.fallback = fallback;
        Ok(Some(chance))
    }

    /// Probability that independent draws from the original seats'
    /// ranges are disjoint after each seat filters out this board.
    /// To compare different boards, also include each seat's mass
    /// remaining after that filter.
    pub fn compatible(&self) -> f64 {
        self.compatible
    }

    pub fn board(&self) -> [Card; 4] {
        self.board
    }
    pub fn seats(&self) -> [usize; 2] {
        self.seats
    }
    /// First to act, then last to act.
    pub fn hands(&self) -> [&[Hand]; 2] {
        self.hands.each_ref().map(Vec::as_slice)
    }
    /// Number of positive-weight pairs relying on a missing earlier policy
    /// at each seat, before collisions. Zero for caller-supplied ranges.
    pub fn fallback(&self) -> [u16; 6] {
        self.fallback
    }

    fn lookup(&self, ids: [u16; 2]) -> Option<(&Hand, &Hand, [Card; 4])> {
        let [x, y] = self.hands.each_ref();
        let a = &x[x.binary_search_by_key(&ids[0], |h| h.combo).ok()?];
        let b = &y[y.binary_search_by_key(&ids[1], |h| h.combo).ok()?];
        Some((a, b, a.together(b)?))
    }
    /// Joint probability at the turn. Unknown or conflicting pairs have zero mass.
    pub fn pair(&self, ids: [u16; 2]) -> f64 {
        let Some((a, b, cards)) = self.lookup(ids) else {
            return 0.;
        };
        a.weight * b.weight * self.folded.free(&cards).expect("distinct off-board cards")
            / self.total
    }
    pub fn rivers(&self, ids: [u16; 2]) -> Result<[f64; 52], &'static str> {
        let (_, _, cards) = self
            .lookup(ids)
            .ok_or("Choose two compatible hands in the live ranges.")?;
        self.folded.rivers(cards)
    }
}
