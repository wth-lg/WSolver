use super::*;
use chop_solver::cards::{rank, suit};
use wsolver::equity::features::{self, Category as Made, Detail as Pair, Hand};

pub(super) struct Group {
    pub name: &'static str,
    pub note: &'static str,
    pub ids: Vec<usize>,
    pub cells: [bool; CLASSES],
}

impl Group {
    pub fn contains(&self, i: usize) -> bool {
        self.cells[i]
    }
}

type Rule = (&'static str, &'static str, fn(&Hand, [Card; 2]) -> bool);

const STRENGTH: &[Rule] = &[
    ("High card", "No pair, straight or flush.", |h, _| {
        h.category == Made::HighCard
    }),
    (
        "One pair",
        "Exactly one pair. It may be on the board.",
        |h, _| h.category == Made::OnePair,
    ),
    (
        "Two pair",
        "Two different pairs in the best five cards.",
        |h, _| h.category == Made::TwoPair,
    ),
    (
        "Three of a kind",
        "Three matching ranks without a second pair.",
        |h, _| h.category == Made::ThreeOfAKind,
    ),
    (
        "Straight",
        "Five consecutive ranks without a stronger hand.",
        |h, _| h.category == Made::Straight,
    ),
    (
        "Flush",
        "Five cards of one suit without a stronger hand.",
        |h, _| h.category == Made::Flush,
    ),
    ("Full house", "Three matching ranks plus a pair.", |h, _| {
        h.category == Made::FullHouse
    }),
    ("Four of a kind", "Four cards of one rank.", |h, _| {
        h.category == Made::FourOfAKind
    }),
    (
        "Straight flush",
        "Five consecutive cards in one suit.",
        |h, _| h.category == Made::StraightFlush,
    ),
];
const PAIRS: &[Rule] = &[
    (
        "Top pair",
        "One pair using a card that matches the top rank.",
        |h, _| h.detail == Some(Pair::TopPair),
    ),
    (
        "Middle pair",
        "Pairs a rank between the highest and lowest.",
        |h, _| h.detail == Some(Pair::MiddlePair),
    ),
    (
        "Bottom pair",
        "One pair matching the lowest board rank.",
        |h, _| h.detail == Some(Pair::BottomPair),
    ),
    (
        "Overpair",
        "A pocket pair higher than every board card.",
        |h, _| h.detail == Some(Pair::Overpair),
    ),
    ("Between", "A pocket pair between board ranks.", |h, _| {
        h.detail == Some(Pair::PocketBetween)
    }),
    (
        "Underpair",
        "A pocket pair below every board card.",
        |h, _| h.detail == Some(Pair::Underpair),
    ),
    ("Board pair", "The board makes the only pair.", |h, _| {
        h.detail == Some(Pair::BoardPair)
    }),
];
const DRAWS: &[Rule] = &[
    (
        "Flush draw",
        "A next card can make a flush using your hand.",
        |h, _| h.draws.flush != 0,
    ),
    (
        "Straight draw",
        "A next card can complete your straight.",
        |h, _| h.draws.straight != 0,
    ),
    (
        "Both draws",
        "Can make a straight and can make a flush.",
        |h, _| h.draws.straight != 0 && h.draws.flush != 0,
    ),
    (
        "Either draw",
        "At least one straight or flush completion.",
        |h, _| h.draws.completions() != 0,
    ),
    (
        "One rank",
        "Only one rank completes the straight.",
        |h, _| h.draws.straight_ranks().count() == 1,
    ),
    (
        "Several ranks",
        "Multiple ranks can complete the straight.",
        |h, _| h.draws.straight_ranks().count() > 1,
    ),
];
const SHAPES: &[Rule] = &[
    (
        "Pocket pairs",
        "Both cards have the same rank.",
        |_, [a, b]| rank(a) == rank(b),
    ),
    ("Suited", "Both cards have the same suit.", |_, [a, b]| {
        suit(a) == suit(b)
    }),
    (
        "Offsuit",
        "Two different ranks in different suits.",
        |_, [a, b]| rank(a) != rank(b) && suit(a) != suit(b),
    ),
    (
        "Broadway",
        "Two cards ranked ten or higher, pairs included.",
        |_, [a, b]| rank(a).min(rank(b)) >= 8,
    ),
    (
        "Suited aces",
        "An ace and a second card of the same suit.",
        |_, [a, b]| rank(a).max(rank(b)) == 12 && suit(a) == suit(b),
    ),
    (
        "Suited connectors",
        "Adjacent ranks in one suit, from 32s to AKs.",
        |_, [a, b]| suit(a) == suit(b) && rank(a).abs_diff(rank(b)) == 1,
    ),
];

pub(super) fn classify(draft: &Draft) -> [Vec<Group>; 4] {
    let rules = [STRENGTH, PAIRS, DRAWS, SHAPES];
    let mut groups = rules.map(|rules| {
        rules
            .iter()
            .map(|&(name, note, _)| Group {
                name,
                note,
                ids: Vec::new(),
                cells: [false; CLASSES],
            })
            .collect::<Vec<_>>()
    });
    for (i, cell) in draft.live.iter().enumerate() {
        for &id in cell {
            let cards = combo_cards(id);
            let h = features::describe(&draft.board, cards).expect("unblocked holding");
            for (family, rules) in groups.iter_mut().zip(rules) {
                for (group, (_, _, matches)) in family.iter_mut().zip(rules) {
                    if matches(&h, cards) {
                        group.ids.push(id);
                        group.cells[i] = true;
                    }
                }
            }
        }
    }
    groups
}
