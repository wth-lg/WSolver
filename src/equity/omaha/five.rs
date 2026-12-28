//! Packed strength for exactly five distinct cards already validated by Omaha.

use super::Category::*;
use chop_solver::cards::{Card, rank, suit};

// Insert the lowest remaining rank at the front, leaving unused low nibbles zero.
#[inline]
fn pack<const N: usize>(mut ranks: u32) -> u32 {
    let mut value = 0;
    for _ in 0..N {
        value = (value >> 4) | (ranks.trailing_zeros() << 16);
        ranks &= ranks - 1;
    }
    value
}

#[inline]
pub(super) fn strength(cards: [Card; 5]) -> u32 {
    // Each mask includes ranks occurring at least once, twice or three times.
    let (mut ranks, mut pairs, mut trips) = (0u32, 0u32, 0u32);
    for card in cards {
        let bit = 1 << rank(card);
        trips |= pairs & bit;
        pairs |= ranks & bit;
        ranks |= bit;
    }

    let singles = ranks ^ pairs;
    let (category, value) = match ranks.count_ones() {
        5 => {
            let flush = cards[1..].iter().all(|&c| suit(c) == suit(cards[0]));
            let low = ranks.trailing_zeros();
            // Straights use just the low nibble. In a wheel the five has rank 3.
            if ranks == 0x100f || ranks == 0x1f << low {
                let high = if ranks == 0x100f { 3 } else { low + 4 };
                (if flush { StraightFlush } else { Straight }, high)
            } else {
                (if flush { Flush } else { HighCard }, pack::<5>(ranks))
            }
        }
        4 => (OnePair, pack::<1>(pairs) | pack::<3>(singles) >> 4),
        3 if trips == 0 => (TwoPair, pack::<2>(pairs) | pack::<1>(singles) >> 8),
        3 => (ThreeOfAKind, pack::<1>(trips) | pack::<2>(singles) >> 4),
        // With two ranks the other rank is either paired or a lone kicker.
        _ => (
            if singles == 0 { FullHouse } else { FourOfAKind },
            pack::<1>(trips) | pack::<1>(ranks ^ trips) >> 4,
        ),
    };
    (category as u32) << 20 | value
}

#[test]
fn matches_packed_categories_and_kickers() {
    for hand in [
        "AdKs9h7c2h",
        "4d4sTh8c5h",
        "AhAd6s6cKs",
        "3c3d3sAh9h",
        "As2s3c4h5h",
        "KdTd6d5d2d",
        "5s5c5hKcKs",
        "7s7c7h7dAs",
        "As2s3s4s5s",
        "TcJcQcKcAc",
    ] {
        let cards = chop_solver::cards::parse_board(hand).unwrap();
        let expected = chop_solver::eval::evaluate(&cards);
        assert_eq!(strength(cards.try_into().unwrap()), expected, "{hand}");
    }
}
