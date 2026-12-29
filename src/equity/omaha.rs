//! Exact heads-up Omaha high with four private cards per player.

use super::{Options, Outcome, Row, complete};
use chop_solver::cards::{Card, parse_board, parse_card};
use rayon::prelude::*;
use std::{cmp::Ordering, collections::BTreeMap};

pub mod call;
pub mod deals;
mod five;
pub mod postflop;
pub mod preflop;
pub mod profile;
mod range;
mod ranks;
pub mod river;
mod sweep;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    HighCard,
    OnePair,
    TwoPair,
    ThreeOfAKind,
    Straight,
    Flush,
    FullHouse,
    FourOfAKind,
    StraightFlush,
}

/// One best five. Higher ranks win and equal ranks split the pot.
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub hole: [Card; 2],
    pub board: [Card; 3],
    pub category: Category,
    pub rank: u32,
}

/// Parse a single unweighted holding such as `AcAdKhQh`.
pub fn parse_hand(text: &str) -> Result<[Card; 4], String> {
    const EXPECTED: &str = "expected four hole cards, e.g. AcAdKhQh";
    let mut cards = [0; 4];
    let mut rest = text.trim();
    for i in 0..4 {
        let (name, tail) = rest.split_at_checked(2).ok_or(EXPECTED)?;
        let card = parse_card(name)?;
        if cards[..i].contains(&card) {
            return Err(format!("hand {text:?} repeats {name}"));
        }
        cards[i] = card;
        rest = tail.trim_start();
    }
    if !rest.is_empty() {
        return Err(EXPECTED.into());
    }
    Ok(cards)
}

/// Select exactly two private cards and three public cards on any postflop street.
pub fn best_five(board: &[Card], hole: [Card; 4]) -> Result<Selection, String> {
    if !(3..=5).contains(&board.len()) {
        return Err("expected a flop, turn or river (3 to 5 board cards)".into());
    }
    let mut seen = 0u64;
    for &card in board.iter().chain(&hole) {
        if card >= 52 || seen & (1 << card) != 0 {
            return Err("expected distinct cards in the deck".into());
        }
        seen |= 1 << card;
    }
    let (rank, hole, board) = select(board, hole);
    Ok(Selection::ranked(rank, hole, board))
}

impl Selection {
    fn ranked(rank: u32, hole: [Card; 2], board: [Card; 3]) -> Self {
        // chop-solver 0.7 packs the category above the five kicker nibbles.
        use Category::*;
        let category = [
            HighCard,
            OnePair,
            TwoPair,
            ThreeOfAKind,
            Straight,
            Flush,
            FullHouse,
            FourOfAKind,
            StraightFlush,
        ][(rank >> 20) as usize];
        Self {
            hole,
            board,
            category,
            rank,
        }
    }
}

#[inline]
fn pairs([a, b, c, d]: [Card; 4]) -> [[Card; 2]; 6] {
    [[a, b], [a, c], [a, d], [b, c], [b, d], [c, d]]
}

#[inline]
fn select(board: &[Card], hand: [Card; 4]) -> (u32, [Card; 2], [Card; 3]) {
    let mut best = (0, [0; 2], [0; 3]);
    for i in 0..board.len() - 2 {
        for j in i + 1..board.len() - 1 {
            for &z in &board[j + 1..] {
                let (x, y) = (board[i], board[j]);
                for [p, q] in pairs(hand) {
                    let rank = five::strength([p, q, x, y, z]);
                    if rank > best.0 {
                        best = (rank, [p, q], [x, y, z]);
                    }
                }
            }
        }
    }
    best
}

/// A distinct holding with its original frequency in (0, 1].
#[derive(Clone, Copy, Debug)]
pub struct Combo {
    pub cards: [Card; 4],
    pub weight: f64,
}

#[derive(Debug)]
pub struct Player {
    pub overall: Outcome,
    /// Only hands with a legal opponent appear, in canonical card order.
    pub combos: Vec<Row<Combo>>,
}

#[derive(Debug)]
pub struct Equity {
    pub board: Vec<Card>,
    pub players: [Player; 2],
    /// Four-card hands scored on complete boards, counted separately per side.
    pub evaluations: usize,
    /// Legal pairs of holdings times legal runouts per pair, before weighting.
    pub showdowns: usize,
}

/// Parse explicit combos such as `AcAdKhQh:0.5,AsKsQdJc`. The last frequency
/// wins even if the same four cards appear in a different order.
pub fn parse_range(text: &str) -> Result<Vec<Combo>, String> {
    let mut hands = BTreeMap::new();
    for entry in text.split(',') {
        let (hand, value) = entry.split_once(':').unwrap_or((entry, "1"));
        let mut cards = parse_hand(hand.trim())?;
        cards.sort_unstable_by(|a, b| b.cmp(a));
        let weight: f64 = value.trim().parse().map_err(|_| "invalid combo weight")?;
        if !(weight > 0. && weight <= 1.) {
            return Err("expected a positive combo weight at most 1".into());
        }
        hands.insert(cards, weight);
    }
    Ok(hands
        .into_iter()
        .map(|(cards, weight)| Combo { cards, weight })
        .collect())
}

fn mask(cards: &[Card]) -> u64 {
    cards.iter().fold(0, |bits, c| bits | (1 << c))
}

/// Enumerate every legal showdown. Each pair contributes the product of its
/// frequencies on each runout. Call off the UI thread.
///
/// `max_evaluations` bounds both complete Omaha hand scores (60 five-card
/// candidates each) and candidate pair comparisons, including blocked pairs.
/// Both checks precede ranking. Only legal showdowns contribute to reach.
pub fn calculate(board: &str, ranges: [&str; 2], options: Options) -> Result<Equity, String> {
    if board.len() + ranges[0].len() + ranges[1].len() > crate::MAX_INPUT_BYTES {
        return Err("equity input exceeds 1 MiB".into());
    }
    let board = parse_board(board)?;
    let per_hand = match board.len() {
        3 => 45 * 44 / 2,
        4 => 44,
        5 => 1,
        _ => return Err("expected a flop, turn or river (3 to 5 board cards)".into()),
    };
    let dead = mask(&board);
    let live = |text| -> Result<_, String> {
        let mut combos = parse_range(text)?;
        combos.retain(|h| mask(&h.cards) & dead == 0);
        Ok(combos)
    };
    let (left, right) = (live(ranges[0])?, live(ranges[1])?);
    let mut full = [0; 5];
    full[..board.len()].copy_from_slice(&board);
    let mut boards = Vec::new();
    complete(full, board.len(), 0, &mut boards);

    let evaluations = (left.len() + right.len()) * per_hand;
    let comparisons = left
        .len()
        .checked_mul(right.len())
        .and_then(|pairs| pairs.checked_mul(boards.len()))
        .ok_or("too many Omaha comparisons")?;
    if evaluations.max(comparisons) > options.max_evaluations {
        return Err(format!(
            "need {evaluations} Omaha evaluations and up to {comparisons} comparisons, limit is {} each",
            options.max_evaluations
        ));
    }
    if !left
        .iter()
        .any(|a| right.iter().any(|b| mask(&a.cards) & mask(&b.cards) == 0))
    {
        return Err("no pair of hands can be dealt together on this board".into());
    }

    // One row per combo. Zero marks boards blocked by that combo. Every legal
    // five-card rank is positive, including the lowest high card.
    let n = boards.len();
    let mut ranks = vec![0u32; (left.len() + right.len()) * n];
    crate::pool(options.threads, &mut None)?.install(|| {
        // Building all pairs costs about 180 direct scores. Leave a margin
        // for constructing the table and looking up the six pairs per hand.
        if n == 1 && ranks.len() >= 384 {
            let table = ranks::RiverRanks::new(&boards[0]);
            ranks
                .par_iter_mut()
                .zip(left.par_iter().chain(&right))
                .for_each(|(dst, hand)| *dst = table.score(hand.cards));
            return;
        }
        ranks
            .par_chunks_mut(n)
            .zip(left.par_iter().chain(&right))
            .for_each(|(row, hand)| {
                let held = mask(&hand.cards);
                for (dst, board) in row.iter_mut().zip(&boards) {
                    if held & mask(board) == 0 {
                        *dst = select(board, hand.cards).0;
                    }
                }
            });
    });

    // Reduce in canonical pair order, independent of worker scheduling.
    let (left_ranks, right_ranks) = ranks.split_at(left.len() * n);
    let mut a_counts = vec![Outcome::default(); left.len()];
    let mut b_counts = vec![Outcome::default(); right.len()];
    let mut showdowns = 0;
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            if mask(&a.cards) & mask(&b.cards) != 0 {
                continue;
            }
            let weight = a.weight * b.weight;
            if !weight.is_normal() {
                return Err("combined combo weight is too small".into());
            }
            let [wins, ties, losses] = count(
                &left_ranks[i * n..(i + 1) * n],
                &right_ranks[j * n..(j + 1) * n],
            );
            showdowns += wins + ties + losses;
            let win = wins as f64 * weight;
            let tie = ties as f64 * weight;
            let loss = losses as f64 * weight;
            a_counts[i].add(Outcome { win, tie, loss });
            b_counts[j].add(Outcome {
                win: loss,
                tie,
                loss: win,
            });
        }
    }
    Ok(Equity {
        board,
        players: [summarize(left, a_counts), summarize(right, b_counts)],
        evaluations,
        showdowns,
    })
}

fn count(left: &[u32], right: &[u32]) -> [usize; 3] {
    let mut counts = [0; 3];
    for (&a, &b) in left.iter().zip(right) {
        if a != 0 && b != 0 {
            match a.cmp(&b) {
                Ordering::Greater => counts[0] += 1,
                Ordering::Equal => counts[1] += 1,
                Ordering::Less => counts[2] += 1,
            }
        }
    }
    counts
}

fn summarize(hands: Vec<Combo>, counts: Vec<Outcome>) -> Player {
    let mut overall = Outcome::default();
    for &result in &counts {
        overall.add(result);
    }
    let combos = hands
        .into_iter()
        .zip(counts)
        .filter(|(_, result)| result.total() > 0.)
        .map(|(hand, result)| Row::new(hand, result, overall.total()))
        .collect();
    Player {
        overall: overall.normalized(),
        combos,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cannot_play_the_royal_flush_on_the_board() {
        let board = parse_board("AhKhQhJhTh").unwrap();
        let hole = parse_hand("9h8h2c3d").unwrap();
        let first = best_five(&board, hole).unwrap();
        let second = best_five(&board, parse_hand("AsAdKcKd").unwrap()).unwrap();
        assert_eq!(first.hole, hole[..2]);
        assert_eq!(first.board, board[2..]);
        assert_eq!(first.category, Category::StraightFlush);
        assert_eq!(second.category, Category::Straight);
        assert!(first.rank > second.rank);
        assert!(best_five(&board, [0, 1, 2, 52]).is_err());
        assert!(best_five(&board, parse_hand("Ah8h2c3d").unwrap()).is_err());
    }

    #[test]
    fn weighted_flop_excludes_board_and_opponent_blockers() {
        let result = calculate(
            "Ah7h2c",
            [
                "KhQhJcTc:0.5,AdAs9d8d,AhJsKsQd",
                "Ac7d6s5s,KhTh9s8s:0.5,Ad7s6d5d:0.25",
            ],
            Options::default(),
        )
        .unwrap();
        // Legal pairs have weights 8, 2, 16 and 8 in sixteenths.
        assert_eq!(result.showdowns, 4 * 820);
        let [a, b] = result.players;
        assert_eq!(a.overall.win, 20600. / 27880.);
        assert_eq!(a.overall.tie, 216. / 27880.);
        assert_eq!(b.overall.win, 7064. / 27880.);
        assert_eq!(a.combos.len(), 2);
        assert_eq!(a.combos[0].reach, 10. / 34.);
        assert_eq!(a.combos[0].outcome.equity(), 364. / 820.);
        assert_eq!(b.combos[0].reach, 8. / 34.);
    }
}
