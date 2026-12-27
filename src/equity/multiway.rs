//! Exact Hold’em showdown for two to nine seats sharing one pot.
//! No betting, side pots or rake. All remaining boards are equally likely.
//! For a seeded estimate on broader ranges, opt in to [`sample::calculate`].

use chop_solver::{
    cards::{Card, parse_board},
    equity::{COMBOS, combo_cards},
    eval::evaluate,
    range::{Combo, parse_range},
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub mod sample;

const SEATS: usize = 9;
/// Hard limit before removing overlaps between seats.
pub const MAX_DEALS: usize = 20_000_000;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Workers in the private pool, from 1 to 64.
    pub threads: usize,
    /// Allow up to this many candidate deals, from 1 to [`MAX_DEALS`].
    pub max_deals: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            threads: 2,
            max_deals: 2_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    /// Number of ways to complete the board for any legal set of hands.
    pub boards_per_tuple: usize,
    /// Board blockers are removed. Overlaps between seats still count here.
    pub candidate_deals: u128,
}

/// Probabilities and pot fractions in [0, 1] for one seat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Player {
    /// Probability of winning the whole pot outright.
    pub win: f64,
    /// Probability of tying for the best hand.
    pub tie: f64,
    pub loss: f64,
    /// Contribution of ties to equity, counting 1/k for each k-way tie.
    pub tie_share: f64,
}

impl Player {
    /// Expected fraction of the pot including split pots.
    pub fn equity(self) -> f64 {
        self.win + self.tie_share
    }
}

#[derive(Debug, PartialEq)]
pub struct Report {
    pub board: Vec<Card>,
    /// Same order as the supplied ranges.
    pub players: Vec<Player>,
    /// Disjoint assignments of private cards, before weighting.
    pub legal_tuples: usize,
    /// Legal tuples times board completions per tuple.
    pub deals: usize,
}

struct Table {
    board: Vec<Card>,
    ranges: Vec<Vec<Combo>>,
}

impl Table {
    fn parse(board: &str, ranges: &[&str]) -> Result<Self, String> {
        if !(2..=SEATS).contains(&ranges.len()) {
            return Err("Choose between 2 and 9 players.".into());
        }
        if board.len() > 128 {
            return Err("Use at most 128 bytes for the board.".into());
        }
        let board = parse_board(board)?;
        if !matches!(board.len(), 0 | 3..=5) {
            return Err("Leave the board empty or enter 3, 4 or 5 cards.".into());
        }
        let mut hands = Vec::with_capacity(ranges.len());
        for (i, text) in ranges.iter().enumerate() {
            let seat = i + 1;
            if text.len() > 16 * 1024 {
                return Err(format!(
                    "Shorten the range for seat {seat} to 16 KiB or less."
                ));
            }
            let combos = parse_range(text, &board).map_err(|e| format!("Seat {seat}: {e}"))?;
            if combos.is_empty() {
                return Err(format!(
                    "Seat {seat} has no positive-weight hands left on this board."
                ));
            }
            hands.push(combos);
        }
        Ok(Self {
            board,
            ranges: hands,
        })
    }

    fn estimate(&self) -> Estimate {
        let missing = 5 - self.board.len();
        let remaining = 52 - self.board.len() - 2 * self.ranges.len();
        let boards_per_tuple = (1..=missing).fold(1, |n, k| n * (remaining + 1 - k) / k);
        // Even 1326^9 * C(48, 5) fits in u128. Narrow only after the budget check.
        let candidate_deals = self
            .ranges
            .iter()
            .fold(boards_per_tuple as u128, |n, r| n * r.len() as u128);
        Estimate {
            boards_per_tuple,
            candidate_deals,
        }
    }
}

/// Bound the work without searching for compatible hands. An estimate can
/// exceed the budget even when some hands would block one another.
pub fn estimate(board: &str, ranges: &[&str]) -> Result<Estimate, String> {
    Ok(Table::parse(board, ranges)?.estimate())
}

/// Compute exact equity synchronously. Use "" before the flop. Each seat
/// accepts an exact hand or a weighted range like "AA,AsKh:0.5" (16 KiB
/// per seat). Weights use the same f32 parser as heads-up equity. A legal
/// deal has the product of the seats’ weights. Set cancel to true to stop
/// between batches of boards. Cancellation returns Ok(None), never partial odds.
pub fn calculate(
    board: &str,
    ranges: &[&str],
    options: Options,
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    if !(1..=MAX_DEALS).contains(&options.max_deals) {
        return Err(format!("Choose a deal limit between 1 and {MAX_DEALS}."));
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let table = Table::parse(board, ranges)?;
    let Estimate {
        boards_per_tuple,
        candidate_deals,
    } = table.estimate();
    if candidate_deals > options.max_deals as u128 {
        return Err(format!(
            "This may need {candidate_deals} deals. The limit is {}. Narrow the ranges or add board cards.",
            options.max_deals
        ));
    }

    // Split preflop by the two lowest board cards. Early pairs have more
    // completions, so interleave them across a fixed set of ordered sums.
    let prefixes = if table.board.is_empty() { COMBOS } else { 1 };
    let jobs = candidate_deals as usize / boards_per_tuple * prefixes;
    let groups = jobs.min(256);
    let chunks: Vec<_> = crate::pool(options.threads, &mut None)?.install(|| {
        (0..groups)
            .into_par_iter()
            .map(|start| {
                let mut tally = Tally::default();
                for job in (start..jobs).step_by(groups) {
                    if cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    table.visit(job / prefixes, job % prefixes, &mut tally);
                }
                Some(tally)
            })
            .collect()
    });
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let mut players = vec![Player::default(); ranges.len()];
    let mut deals = 0;
    for chunk in chunks {
        // A worker may have stopped even if the caller has since cleared the flag.
        let Some(chunk) = chunk else {
            return Ok(None);
        };
        deals += chunk.deals;
        for (p, c) in players.iter_mut().zip(chunk.players) {
            p.win += c.win;
            p.tie += c.tie;
            p.loss += c.loss;
            p.tie_share += c.tie_share;
        }
    }
    if deals == 0 {
        return Err("No deal gives every player two different, unshared cards.".into());
    }
    for p in &mut players {
        let mass = p.win + p.tie + p.loss;
        p.win /= mass;
        p.tie /= mass;
        p.loss /= mass;
        p.tie_share /= mass;
    }
    Ok(Some(Report {
        board: table.board,
        players,
        legal_tuples: deals / boards_per_tuple,
        deals,
    }))
}

impl Table {
    fn visit(&self, mut tuple: usize, prefix: usize, tally: &mut Tally) {
        let mut board = [0; 5];
        let mut n = self.board.len();
        board[..n].copy_from_slice(&self.board);
        let mut deck = (1u64 << 52) - 1;
        for &card in &self.board {
            deck &= !(1 << card);
        }
        let mut hands = [[0; 2]; SEATS];
        let hands = &mut hands[..self.ranges.len()];
        // A common scale cancels in normalization. Even nine smallest
        // positive f32 weights leave a normal f64 product (2^(512 - 9*149)).
        let mut weight = 2.0_f64.powi(512);
        for (hand, range) in hands.iter_mut().zip(&self.ranges) {
            let combo = range[tuple % range.len()];
            tuple /= range.len();
            *hand = combo.cards;
            let [a, b] = *hand;
            let mask = (1 << a) | (1 << b);
            if deck & mask != mask {
                return;
            }
            deck ^= mask;
            weight *= f64::from(combo.weight);
        }
        if n == 0 {
            let [a, b] = combo_cards(prefix);
            let mask = (1 << a) | (1 << b);
            if deck & mask != mask {
                return;
            }
            board[..2].copy_from_slice(&[a, b]);
            n = 2;
            deck &= u64::MAX << (a.max(b) + 1);
        }
        tally.complete(hands, &mut board, n, deck, weight);
    }
}

#[derive(Default)]
struct Tally {
    players: [Player; SEATS],
    deals: usize,
}

impl Tally {
    fn complete(
        &mut self,
        hands: &[[Card; 2]],
        board: &mut [Card; 5],
        n: usize,
        mut deck: u64,
        weight: f64,
    ) {
        if n < 5 {
            while deck != 0 {
                board[n] = deck.trailing_zeros() as Card;
                deck &= deck - 1;
                self.complete(hands, board, n + 1, deck, weight);
            }
            return;
        }

        self.deals += 1;
        let [c, d, e, f, g] = *board;
        let mut ranks = [0; SEATS];
        let ranks = &mut ranks[..hands.len()];
        for (rank, &[a, b]) in ranks.iter_mut().zip(hands) {
            *rank = evaluate(&[a, b, c, d, e, f, g]);
        }
        let best = *ranks.iter().max().unwrap();
        let winners = ranks.iter().filter(|&&r| r == best).count();
        for (p, &rank) in self.players.iter_mut().zip(ranks.iter()) {
            if rank != best {
                p.loss += weight;
            } else if winners == 1 {
                p.win += weight;
            } else {
                p.tie += weight;
                p.tie_share += weight / winners as f64;
            }
        }
    }
}
