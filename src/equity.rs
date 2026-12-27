//! Exact heads-up Hold'em showdown probabilities. Use [`preflop::calculate`]
//! before the flop and [`calculate`] with three to five board cards.
//! Each legal deal has the product of its two range weights. All legal board
//! completions have equal probability. There is no betting or rake.

use chop_solver::{
    cards::{Card, parse_board, rank, suit},
    equity::{COMBOS, combo_cards, combo_index},
    eval::evaluate,
    range::{Combo, parse_range},
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub mod features;
pub mod line;
pub mod multiway;
pub mod omaha;
pub mod preflop;
pub mod river;
pub mod runouts;
pub mod sweep;
pub mod symmetry;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Rayon workers in this job's private pool (1 to 64).
    pub threads: usize,
    /// Maximum seven-card evaluations across both ranges. Shared combos count once.
    pub max_evaluations: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            threads: 2,
            max_evaluations: (49 * 48 / 2) * (47 * 46 / 2),
        }
    }
}

/// Probabilities in [0, 1], conditional on reaching this hand or range.
#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome {
    pub win: f64,
    pub tie: f64,
    pub loss: f64,
}

impl Outcome {
    /// Expected fraction of the pot, splitting each tie equally.
    pub fn equity(self) -> f64 {
        self.win + 0.5 * self.tie
    }

    fn total(self) -> f64 {
        self.win + self.tie + self.loss
    }

    fn normalized(self) -> Self {
        let n = self.total();
        Self {
            win: self.win / n,
            tie: self.tie / n,
            loss: self.loss / n,
        }
    }

    fn add(&mut self, other: Self) {
        self.win += other.win;
        self.tie += other.tie;
        self.loss += other.loss;
    }
}

#[derive(Debug)]
pub struct Row<T> {
    pub hand: T,
    /// Fraction of all legal weighted deals containing this hand, in [0, 1].
    pub reach: f64,
    pub outcome: Outcome,
}

#[derive(Debug)]
pub struct Player {
    pub overall: Outcome,
    /// Live combos in class order. Each combo retains its input weight.
    pub combos: Vec<Row<Combo>>,
    /// Live classes in row-major grid order. AA is 0, AKs is 1, AKo is 13.
    pub classes: Vec<Row<usize>>,
}

#[derive(Debug)]
pub struct Equity {
    /// Known cards in the supplied order.
    pub board: Vec<Card>,
    /// Same order as the input ranges.
    pub players: [Player; 2],
    /// Number of distinct legal (combo, five-card board) evaluations.
    pub evaluations: usize,
}

impl<T> Row<T> {
    fn new(hand: T, result: Outcome, total: f64) -> Self {
        Self {
            hand,
            reach: result.total() / total,
            outcome: result.normalized(),
        }
    }
}

struct Hand {
    cards: [Card; 2],
    original: [f32; 2],
    weights: [f64; 2],
}

/// Runs synchronously. Accepts exact hands and chop_solver ranges such as "TT+,AKs:0.5,AhKh".
/// The last weight for a combo wins. Zero-weight and blocked combos drop out.
/// Returns an error for invalid inputs, no legal deal or work above the limit.
/// The default budget covers all hands against all hands on any supported street.
pub fn calculate(board: &str, ranges: [&str; 2], options: Options) -> Result<Equity, String> {
    if board.len() + ranges[0].len() + ranges[1].len() > crate::MAX_INPUT_BYTES {
        return Err("equity input exceeds 1 MiB".into());
    }
    let board = parse_board(board)?;
    if !(3..=5).contains(&board.len()) {
        return Err("expected a flop, turn or river (3 to 5 board cards)".into());
    }
    let hands = parse_hands(ranges, &board)?;
    showdown(board, &hands, options, &AtomicBool::new(false))
}

fn showdown(
    board: Vec<Card>,
    hands: &[Hand],
    options: Options,
    cancel: &AtomicBool,
) -> Result<Equity, String> {
    let evaluations_per_hand = match board.len() {
        3 => 47 * 46 / 2,
        4 => 46,
        _ => 1,
    };
    let evaluations = hands.len() * evaluations_per_hand;
    if evaluations > options.max_evaluations {
        return Err(format!(
            "need {evaluations} evaluations, limit is {}",
            options.max_evaluations
        ));
    }

    let mut full = [0; 5];
    full[..board.len()].copy_from_slice(&board);
    let mut boards = Vec::new();
    complete(full, board.len(), 0, &mut boards);
    // Fixed chunks and ordered reduction keep the sums independent of worker count.
    let chunks: Vec<_> = crate::pool(options.threads, &mut None)?.install(|| {
        boards
            .par_chunks(32)
            .map(|chunk| tally(hands, chunk, cancel))
            .collect()
    });
    let mut counts = vec![[Outcome::default(); 2]; hands.len()];
    for chunk in chunks {
        for (dst, src) in counts.iter_mut().zip(chunk?) {
            dst[0].add(src[0]);
            dst[1].add(src[1]);
        }
    }
    let players = [0, 1].map(|side| summarize(hands, &counts, side));
    check_cancel(cancel)?;
    Ok(Equity {
        board,
        players,
        evaluations,
    })
}

fn parse_hands(ranges: [&str; 2], board: &[Card]) -> Result<Vec<Hand>, String> {
    let ranges = [
        parse_range(ranges[0], board)?,
        parse_range(ranges[1], board)?,
    ];
    // Preflop the win table itself identifies disjoint hands.
    if !board.is_empty()
        && !ranges[0]
            .iter()
            .any(|a| ranges[1].iter().any(|b| !a.overlaps(b)))
    {
        return Err("no pair of hands can be dealt together on this board".into());
    }
    Ok(merge(ranges.map(|range| {
        range.into_iter().map(|c| (c, f64::from(c.weight)))
    })))
}

fn merge(ranges: [impl Iterator<Item = (Combo, f64)>; 2]) -> Vec<Hand> {
    let mut hands: Vec<_> = (0..COMBOS)
        .map(|i| Hand {
            cards: combo_cards(i),
            original: [0.; 2],
            weights: [0.; 2],
        })
        .collect();
    for (side, range) in ranges.into_iter().enumerate() {
        for (combo, weight) in range {
            let [a, b] = combo.cards;
            let hand = &mut hands[combo_index(a, b)];
            hand.original[side] = combo.weight;
            hand.weights[side] = weight;
        }
    }
    hands.retain(|h| h.weights != [0.; 2]);
    hands
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("equity calculation cancelled".into());
    }
    Ok(())
}

fn tally(
    hands: &[Hand],
    chunk: &[[Card; 5]],
    cancel: &AtomicBool,
) -> Result<Vec<[Outcome; 2]>, String> {
    check_cancel(cancel)?;
    let mut counts = vec![[Outcome::default(); 2]; hands.len()];
    let mut ranked = Vec::with_capacity(hands.len());
    for &board in chunk {
        check_cancel(cancel)?;
        ranked.clear();
        for (i, hand) in hands.iter().enumerate() {
            let [a, b] = hand.cards;
            if !board.contains(&a) && !board.contains(&b) {
                let [c, d, e, f, g] = board;
                ranked.push((evaluate(&[a, b, c, d, e, f, g]), i));
            }
        }
        ranked.sort_unstable();
        score(hands, &mut ranked, &mut counts);
    }
    Ok(counts)
}

// Increasing card IDs enumerate each unordered turn/river pair once.
fn complete(mut board: [Card; 5], len: usize, first: Card, out: &mut Vec<[Card; 5]>) {
    if len == 5 {
        out.push(board);
        return;
    }
    for card in first..52 {
        if !board[..len].contains(&card) {
            board[len] = card;
            complete(board, len + 1, card + 1, out);
        }
    }
}

struct Mass {
    total: [f64; 2],
    blocked: [[f64; 2]; 52],
}

impl Mass {
    const EMPTY: Self = Self {
        total: [0.; 2],
        blocked: [[0.; 2]; 52],
    };

    fn add(&mut self, hand: &Hand) {
        for (side, weight) in hand.weights.into_iter().enumerate() {
            self.total[side] += weight;
            for c in hand.cards {
                self.blocked[c as usize][side] += weight;
            }
        }
    }

    fn available<'a>(
        &self,
        hand: &Hand,
        other: usize,
        same: f64,
        opponents: impl Iterator<Item = &'a Hand>,
    ) -> f64 {
        let [a, b] = hand.cards;
        // Only the identical hand occurs in both blocker sums.
        let total = self.total[other];
        let left = total - self.blocked[a as usize][other] - self.blocked[b as usize][other] + same;
        if left < total * 1e-6 {
            // Sum directly if card removal would cancel nearly all significant digits.
            return opponents
                .filter(|h| !h.cards.contains(&a) && !h.cards.contains(&b))
                .map(|h| h.weights[other])
                .sum();
        }
        left
    }
}

fn score(hands: &[Hand], ranked: &mut [(u32, usize)], counts: &mut [[Outcome; 2]]) {
    let lookup = |&(_, i): &(u32, usize)| &hands[i];
    // The prefix contains strictly weaker hands on the first pass and stronger
    // hands on the second. Score ties once, before adding the group to the prefix.
    for wins in [true, false] {
        if !wins {
            ranked.reverse();
        }
        let mut prefix = Mass::EMPTY;
        let mut start = 0;
        for group in ranked.chunk_by(|a, b| a.0 == b.0) {
            let mut tied = Mass::EMPTY;
            if wins {
                for hand in group.iter().map(lookup) {
                    tied.add(hand);
                }
            }
            for &(_, i) in group {
                let hand = &hands[i];
                for (side, row) in counts[i].iter_mut().enumerate() {
                    let weight = hand.weights[side];
                    if weight == 0. {
                        continue;
                    }
                    let other = 1 - side;
                    let prior = ranked[..start].iter().map(lookup);
                    let amount = weight * prefix.available(hand, other, 0., prior);
                    if wins {
                        row.win += amount;
                        let same = hand.weights[other];
                        row.tie +=
                            weight * tied.available(hand, other, same, group.iter().map(lookup));
                    } else {
                        row.loss += amount;
                    }
                }
            }
            for hand in group.iter().map(lookup) {
                prefix.add(hand);
            }
            start += group.len();
        }
    }
}

fn summarize(hands: &[Hand], counts: &[[Outcome; 2]], side: usize) -> Player {
    let mut overall = Outcome::default();
    let mut grid = [Outcome::default(); 169];
    let mut combos = Vec::new();
    for (hand, outcomes) in hands.iter().zip(counts) {
        let result = outcomes[side];
        if result.total() == 0. {
            continue;
        }
        let [a, b] = hand.cards;
        let (hi, lo) = (12 - rank(a), 12 - rank(b));
        let (row, col) = if suit(a) == suit(b) {
            (hi, lo)
        } else {
            (lo, hi)
        };
        let cell = row as usize * 13 + col as usize;
        grid[cell].add(result);
        overall.add(result);
        let combo = Combo {
            cards: hand.cards,
            weight: hand.original[side],
        };
        combos.push((cell, combo, result));
    }
    combos.sort_by_key(|&(cell, _, _)| cell);
    let total = overall.total();
    let combos = combos
        .into_iter()
        .map(|(_, hand, result)| Row::new(hand, result, total))
        .collect();
    let classes = grid
        .into_iter()
        .enumerate()
        .filter(|(_, result)| result.total() > 0.)
        .map(|(cell, result)| Row::new(cell, result, total))
        .collect();
    Player {
        overall: overall.normalized(),
        combos,
        classes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weighted_turn_with_shared_cards() {
        let result = calculate(
            "2c3d4h5s",
            ["AsAd,6c6d:0.5,2c2d", "AsAd,AcAh:0.25,6cKh:0.5"],
            Options::default(),
        )
        .unwrap();
        // Four legal pairs weighted 2, 4, 4 and 1 in eighths, each with 44 rivers.
        let [first, second] = result.players;
        assert_eq!(first.overall.win, 210. / 484.);
        assert_eq!(first.overall.tie, 110. / 484.);
        assert_eq!(second.overall.win, 164. / 484.);
        assert!((first.overall.equity() - 265. / 484.).abs() < 1e-12);
        assert_eq!(first.combos.len(), 2);
        assert_eq!(first.combos[0].reach, 6. / 11.);
        assert_eq!(first.combos[1].outcome.win, 42. / 44.);
        assert_eq!(second.classes[0].reach, 7. / 11.);
    }
}
