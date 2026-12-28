//! Two fixed button decisions on the same unraked Ready cash river.
mod view;
pub(super) use view::{Lesson, show};

use super::{Index, Study};
use chop_solver::{
    cards::{Card, parse_card},
    eval::evaluate,
};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::{
    equity::Outcome,
    navigation::{Next, distribution::Distribution},
};

pub(super) const ITEM: &str = "limp-as7d2c-4h-qd";
pub(super) const ENTRY: &str = "Compare two river hands";

struct Pair {
    board: [Card; 5],
    pot: f32,
    cost: f32,
    gap: f64,
    hands: [Price; 2],
}

struct Price {
    cards: [Card; 2],
    share: f64,
    delta: f64,
}

pub(super) fn load(index: &Index, row: usize, cancel: &AtomicBool) -> Result<Lesson, String> {
    let read = || {
        if index.items.get(row)?.id != ITEM || cancel.load(Ordering::Relaxed) {
            return None;
        }
        // Index::open verifies the target, Compact snapshot and full EV coverage.
        let (_, study) = index.open(row).ok()?;
        compare(&study, cancel).map(Lesson::new)
    };
    read().ok_or_else(|| "Couldn’t verify both river prices. Choose another example.".into())
}

fn compare(study: &Study, cancel: &AtomicBool) -> Option<Pair> {
    let tree = study.solved.tree();
    let root = tree.decisions().first()?;
    let bet = root.choice("bet:3").ok()?;
    let Next::Decision(index) = bet.next else {
        return None;
    };
    let decision = tree.decisions().get(index)?;
    let [fold, call] = decision.choices.as_slice() else {
        return None;
    };
    let node = study.decisions.get(index)?;
    let cost = call.action.amount; // First IP action on the river.
    if root.player != 0
        || decision.player != 1
        || fold.key != "fold"
        || fold.next != Next::Fold
        || call.key != "call"
        || call.next != Next::Showdown
        || cost != bet.action.amount
        || node.actions != [fold.action, call.action]
        || node.pot != tree.spot().pot + cost
        || !node.line_probability.is_finite()
        || node.line_probability <= 0.
    {
        return None;
    }

    let board = study.board.as_slice().try_into().ok()?;
    let holdings = ["9d", "9h"].map(|nine| [nine, "4s"].map(|s| parse_card(s).unwrap()));
    let deals = study.solved.distribution(index).ok()??;
    let outcomes = showdown(board, holdings, &deals, cancel)?;
    let price = |i: usize| {
        let cards = holdings[i];
        let hand = node
            .hands
            .iter()
            .find(|h| cards.iter().all(|c| h.cards.contains(c)))?;
        let [fold, call] = hand.ev.as_slice() else {
            return None;
        };
        let delta = f64::from(*call) - f64::from(*fold);
        let share = outcomes[i].equity();
        let check = share * f64::from(node.pot + cost) - f64::from(cost);
        // The saved f32 prices differ from direct replay by <1e-6 bb on this river.
        // Allow 1e-5 bb for rounding and skip near-indifferent practice choices.
        (hand.deal_share.is_finite()
            && hand.deal_share > 0.
            && (delta - check).abs() <= 1e-5
            && delta.abs() > 0.01)
            .then_some(Price {
                cards,
                share,
                delta,
            })
    };
    let hands = [price(0)?, price(1)?];
    // Only teach the contrast when the better call also beats more betting weight.
    let call = usize::from(hands[1].delta > 0.);
    let fold = 1 - call;
    if hands[call].delta <= 0.
        || hands[fold].delta >= 0.
        || outcomes[call].win <= outcomes[fold].win
    {
        return None;
    }
    Some(Pair {
        board,
        pot: node.pot,
        cost,
        gap: study.gap,
        hands,
    })
}

// For two equal-ranked hands compute each showdown outcome against the
// opponent's bets. Joint marginals would count private blockers twice.
fn showdown(
    [a, b, c, d, e]: [Card; 5],
    hands: [[Card; 2]; 2],
    deals: &Distribution<'_>,
    cancel: &AtomicBool,
) -> Option<[Outcome; 2]> {
    let rank = |[x, y]: [Card; 2]| evaluate(&[a, b, c, d, e, x, y]);
    let hero = rank(hands[0]);
    if hero != rank(hands[1]) {
        return None;
    }
    let mut mass = [Outcome::default(); 2];
    for other in &deals.hands[1 - deals.decision.player] {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let result = hero.cmp(&rank(other.combo.cards));
        for (cards, m) in hands.iter().zip(&mut mass) {
            if !cards.iter().any(|&c| other.combo.holds(c)) {
                match result {
                    std::cmp::Ordering::Greater => m.win += other.reach,
                    std::cmp::Ordering::Equal => m.tie += other.reach,
                    std::cmp::Ordering::Less => m.loss += other.reach,
                }
            }
        }
    }
    for m in &mut mass {
        let total = m.win + m.tie + m.loss;
        if total <= 0. || !total.is_finite() {
            return None;
        }
        m.win /= total;
        m.tie /= total;
        m.loss /= total;
    }
    Some(mass)
}
