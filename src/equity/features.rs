//! Postflop Hold'em hand descriptions, independent of ranges or betting.
//! Card sets use bit `1_u64 << card` in the native deck (2c through As).

use chop_solver::{
    cards::{Card, rank, suit},
    eval::evaluate,
};

/// Weakest to strongest. Compare [Hand::strength] to break ties within a category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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

/// Extra detail for exactly one pair or three of a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    TopPair,
    /// Matches any board rank strictly between the highest and lowest.
    MiddlePair,
    BottomPair,
    Overpair,
    /// A pocket pair between two board ranks.
    PocketBetween,
    Underpair,
    BoardPair,
    /// Both private cards make the three of a kind.
    Set,
    /// One private card matches a pair on the board.
    Trips,
    BoardTrips,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand {
    pub category: Category,
    pub detail: Option<Detail>,
    /// Native evaluate score. Higher wins, equal scores tie.
    pub strength: u32,
    /// Groups first, then kickers, all strongest first. A wheel ends in the ace.
    /// Among interchangeable cards prefer the board, then clubs through spades.
    pub best_five: [Card; 5],
    /// Minimum number of private cards needed to attain this score.
    pub hole_cards_used: u8,
    /// Empty on the river.
    pub draws: Draws,
}

impl Hand {
    /// Short description, including the pair or trips detail where applicable.
    pub fn label(&self) -> &'static str {
        use Category::*;
        use Detail::*;
        match self.detail {
            Some(TopPair) => "Top pair",
            Some(MiddlePair) => "Middle pair",
            Some(BottomPair) => "Bottom pair",
            Some(Overpair) => "Overpair",
            Some(PocketBetween) => "Pocket pair between board ranks",
            Some(Underpair) => "Underpair",
            Some(BoardPair) => "Pair on board",
            Some(Set) => "Set",
            Some(Trips) => "Trips",
            Some(BoardTrips) => "Three of a kind on board",
            None => match self.category {
                HighCard => "High card",
                OnePair => "One pair",
                TwoPair => "Two pair",
                ThreeOfAKind => "Three of a kind",
                Straight => "Straight",
                Flush => "Flush",
                FullHouse => "Full house",
                FourOfAKind => "Four of a kind",
                StraightFlush => "Straight flush",
            },
        }
    }

    pub fn plays_board(&self) -> bool {
        self.hole_cards_used == 0
    }

    /// Side cards breaking ties for pairs, two pair, trips or quads.
    pub fn kickers(&self) -> &[Card] {
        use Category::*;
        match self.category {
            OnePair => &self.best_five[2..],
            ThreeOfAKind => &self.best_five[3..],
            TwoPair | FourOfAKind => &self.best_five[4..],
            _ => &[],
        }
    }
}

/// Exact next-card masks. Every card improves the current hand and beats
/// the new board alone. None of these conditions guarantees winning a pot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Draws {
    /// From below a straight, make a straight higher than any on the board.
    /// Includes cards that also complete a flush.
    pub straight: u64,
    /// From below a flush, make a flush (possibly a straight flush).
    pub flush: u64,
    /// Other improvements to a made straight, flush or straight flush.
    /// A straight becoming a flush is counted under flush instead.
    pub redraws: u64,
    /// Subset of the above cards that makes a straight flush.
    pub straight_flush: u64,
}

impl Draws {
    /// Distinct ranks in the straight mask, from deuce (0) to ace (12).
    /// Two ranks can also mean a double gutshot.
    pub fn straight_ranks(self) -> impl Iterator<Item = u8> {
        (0..13).filter(move |&r| self.straight & (15 << (4 * r)) != 0)
    }

    /// Distinct new straight or flush completions, excluding redraws.
    pub fn completions(self) -> u64 {
        self.straight | self.flush
    }
}

/// Describe two private cards on a flop, turn or river. Input order is immaterial.
pub fn describe(board: &[Card], hole: [Card; 2]) -> Result<Hand, String> {
    if !(3..=5).contains(&board.len()) {
        return Err("expected 3 to 5 board cards".into());
    }
    let mut known = 0u64;
    let mut cards = [0; 7];
    for (i, &card) in board.iter().chain(&hole).enumerate() {
        if card >= 52 || known & (1 << card) != 0 {
            return Err("expected distinct cards in the deck".into());
        }
        cards[i] = card;
        known |= 1 << card;
    }
    let public = known ^ (1 << hole[0]) ^ (1 << hole[1]);
    let strength = evaluate(&cards[..board.len() + 2]);
    // chop-solver 0.7 packs the category above five rank nibbles.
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
    ][(strength >> 20) as usize];
    let mut best_five = winning_ranks(category, strength);
    let mut available = known;
    if matches!(category, Flush | StraightFlush) {
        available = (0..4)
            .map(|s| known & (0x0001_1111_1111_1111u64 << s))
            .find(|m| m.count_ones() >= 5)
            .expect("flush suit");
    }
    let mut hole_cards_used = 0;
    for card in &mut best_five {
        let choices = available & (15 << (4 * *card));
        let on_board = choices & public;
        *card = if on_board != 0 {
            on_board.trailing_zeros() as Card
        } else {
            hole_cards_used += 1;
            choices.trailing_zeros() as Card
        };
        available &= !(1 << *card);
    }
    let detail = match category {
        OnePair | ThreeOfAKind => Some(detail(board, hole, category, rank(best_five[0]))),
        _ => None,
    };
    let draws = if board.len() == 5 {
        Draws::default()
    } else {
        draws(board, hole, known, category)
    };
    Ok(Hand {
        category,
        detail,
        strength,
        best_five,
        hole_cards_used,
        draws,
    })
}

fn winning_ranks(category: Category, score: u32) -> [u8; 5] {
    use Category::*;
    let [a, b, c, d, e] = [16, 12, 8, 4, 0].map(|shift| ((score >> shift) & 15u32) as u8);
    match category {
        HighCard | Flush => [a, b, c, d, e],
        OnePair => [a, a, b, c, d],
        TwoPair => [a, a, b, b, c],
        ThreeOfAKind => [a, a, a, b, c],
        // Straights use just the low nibble. Five-high has rank 3.
        Straight | StraightFlush => [e, e - 1, e - 2, e - 3, if e == 3 { 12 } else { e - 4 }],
        FullHouse => [a, a, a, b, b],
        FourOfAKind => [a, a, a, a, b],
    }
}

fn detail(board: &[Card], hole: [Card; 2], category: Category, group: u8) -> Detail {
    use Detail::*;
    let held = hole.into_iter().filter(|&c| rank(c) == group).count();
    if category == Category::ThreeOfAKind {
        return match held {
            2 => Set,
            1 => Trips,
            _ => BoardTrips,
        };
    }
    let lowest = board.iter().map(|&c| rank(c)).min().unwrap();
    let highest = board.iter().map(|&c| rank(c)).max().unwrap();
    match held {
        0 => BoardPair,
        1 if group == highest => TopPair,
        1 if group == lowest => BottomPair,
        1 => MiddlePair,
        _ if group > highest => Overpair,
        _ if group < lowest => Underpair,
        _ => PocketBetween,
    }
}

// A straight or flush needs five distinct ranks. With at most seven cards
// that leaves too few duplicates for a full house or quads.
#[derive(Clone, Copy, Default)]
struct Ranks {
    all: u16,
    suited: [u16; 4],
}

impl Ranks {
    fn with(mut self, card: Card) -> Self {
        self.all |= 1 << rank(card);
        self.suited[suit(card) as usize] |= 1 << rank(card);
        self
    }

    // Compare the strongest pattern, ignoring irrelevant lower patterns.
    fn best(self) -> Pattern {
        if let Some(mut ranks) = self.suited.into_iter().find(|m| m.count_ones() >= 5) {
            if let Some(high) = straight(ranks) {
                return Pattern::StraightFlush(high);
            }
            while ranks.count_ones() > 5 {
                ranks &= ranks - 1;
            }
            Pattern::Flush(ranks)
        } else {
            straight(self.all).map_or(Pattern::None, Pattern::Straight)
        }
    }
}

#[derive(Clone, Copy, PartialOrd, Ord, PartialEq, Eq)]
enum Pattern {
    None,
    Straight(u8),
    Flush(u16),
    StraightFlush(u8),
}

fn straight(mask: u16) -> Option<u8> {
    (4..=12)
        .rev()
        .find(|&high| (mask >> (high - 4)) & 31 == 31)
        .or_else(|| (mask & 0x100f == 0x100f).then_some(3))
}

fn draws(board: &[Card], hole: [Card; 2], known: u64, category: Category) -> Draws {
    let public = board.iter().copied().fold(Ranks::default(), Ranks::with);
    let hand = public.with(hole[0]).with(hole[1]);
    let before = hand.best();
    let mut result = Draws::default();
    let mut unseen = ((1u64 << 52) - 1) & !known;
    while unseen != 0 {
        let card = unseen.trailing_zeros() as Card;
        unseen &= unseen - 1;
        let next = hand.with(card);
        let best = next.best();
        if best <= before {
            continue;
        }
        let board = public.with(card);
        if best <= board.best() {
            continue;
        }
        let bit = 1 << card;
        if category < Category::Straight && straight(next.all) > straight(board.all) {
            result.straight |= bit;
        }
        if category < Category::Flush
            && matches!(best, Pattern::Flush(_) | Pattern::StraightFlush(_))
        {
            result.flush |= bit;
        }
        if matches!(best, Pattern::StraightFlush(_)) {
            result.straight_flush |= bit;
        }
        if result.completions() & bit == 0 {
            result.redraws |= bit;
        }
    }
    result
}

#[cfg(test)]
#[test]
fn overlapping_draws_count_each_card_once() {
    use chop_solver::cards::{parse_board, parse_card};
    let board = parse_board("7h 8h 2s").unwrap();
    let hole = ["9h", "Th"].map(|c| parse_card(c).unwrap());
    let draws = describe(&board, hole).unwrap().draws;
    let shared = (1 << parse_card("6h").unwrap()) | (1 << parse_card("Jh").unwrap());
    assert_eq!(draws.straight & draws.flush, shared);
    assert_eq!(draws.straight_flush, shared);
    assert_eq!(draws.completions().count_ones(), 15);
}
