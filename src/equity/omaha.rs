//! Exact heads-up Omaha high with four private cards per player.

use chop_solver::{
    cards::{Card, parse_board},
    eval::evaluate,
};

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
    parse_board(text)?
        .try_into()
        .map_err(|_| "expected four hole cards, e.g. AcAdKhQh".into())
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
    Ok(Selection {
        hole,
        board,
        category,
        rank,
    })
}

#[inline]
fn select(board: &[Card], [a, b, c, d]: [Card; 4]) -> (u32, [Card; 2], [Card; 3]) {
    let mut best = (0, [0; 2], [0; 3]);
    for i in 0..board.len() - 2 {
        for j in i + 1..board.len() - 1 {
            for &z in &board[j + 1..] {
                let (x, y) = (board[i], board[j]);
                for [p, q] in [[a, b], [a, c], [a, d], [b, c], [b, d], [c, d]] {
                    let rank = evaluate(&[p, q, x, y, z]);
                    if rank > best.0 {
                        best = (rank, [p, q], [x, y, z]);
                    }
                }
            }
        }
    }
    best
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
}
