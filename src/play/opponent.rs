//! Bind the opponent to the frozen navigator, independently of the editor's draft.

use super::{Card, Random, Solved};
use crate::navigation::distribution::Distribution;
use chop_solver::{
    equity::{COMBOS, combo_index},
    range::parse_range,
};

pub(super) fn seat(
    solved: &Solved,
    board: &[Card],
    root: &Distribution<'_>,
) -> Result<usize, &'static str> {
    let tree = solved.tree();
    if board.len() != 5 {
        return Err("Start with a solved river.");
    }
    // Opening decisions always offer check. Responses always offer fold and call.
    // Check the effective sizes after stack clipping, including any shove.
    if tree.decisions().iter().any(|d| d.choices.len() != 2) {
        return Err("Use one bet size per seat and no raises.");
    }

    let mut seat = None;
    for d in tree.decisions() {
        let mut rules = tree
            .spot()
            .locks
            .iter()
            .filter(|l| l.line == d.line)
            .peekable();
        if rules.peek().is_none() {
            continue;
        }
        if seat.replace(d.player).is_some_and(|p| p != d.player) {
            return Err("Lock only one seat to play against it.");
        }
        // At most two decisions per seat. Multiple hand groups can implement
        // one decision. As in both solvers, the last matching mix wins.
        let mut applied = [None; COMBOS];
        for rule in rules {
            if let Some(text) = &rule.hands {
                for hand in parse_range(text, board).map_err(|_| "Invalid locked hands.")? {
                    let [a, b] = hand.cards;
                    applied[combo_index(a, b)] = Some(rule);
                }
            } else {
                applied.fill(Some(rule));
            }
        }
        let mut live = false;
        let report = &solved.solution().nodes[d.index];
        for (hand, row) in root.hands[d.player].iter().zip(&report.combos) {
            let [a, b] = hand.combo.cards;
            let Some(rule) = applied[combo_index(a, b)] else {
                continue;
            };
            let total: f32 = rule.strategy.values().sum();
            if d.choices.iter().any(|c| {
                row.strategy[c.column] != rule.strategy.get(&c.key).copied().unwrap_or(0.) / total
            }) {
                return Err("The solved strategy does not match the locked mix.");
            }
            live |= row.reach > 0. && row.ev.iter().all(|v| v.is_some_and(f32::is_finite));
        }
        if !live {
            return Err("No locked hand has a supported strategy at this decision.");
        }
    }
    seat.ok_or("Solve with a lock before playing the other seat.")
}

pub(super) fn unavailable(solved: &Solved, index: usize, row: usize) -> &'static str {
    match solved.distribution(index) {
        Ok(None) => "No legal deal reaches this line.",
        Ok(Some(d)) => {
            let h = &d.hands[d.decision.player][row];
            if h.reach == 0. {
                "This hand has zero own reach on this line."
            } else if h.probability == 0. {
                "No compatible opposing hand reaches this decision."
            } else {
                "The solve lacks usable precision at this decision."
            }
        }
        Err(_) => "Cannot verify reach on this line.",
    }
}

pub(super) fn pick(
    random: &mut Random,
    weights: impl Iterator<Item = f64> + Clone,
    against_lock: bool,
) -> Result<usize, &'static str> {
    if against_lock {
        // Random::pick draws a 53-bit fraction. Do not silently lose a branch.
        let step = weights.clone().sum::<f64>() / (1_u64 << 53) as f64;
        if weights.clone().any(|w| w > 0. && w < step) {
            return Err("A positive weight is too small to sample reliably.");
        }
    }
    random.pick(weights)
}

#[test]
fn locked_opener_acts_before_the_learner_sees_a_choice() -> Result<(), String> {
    use super::{Hand, Phase, Tree};

    let mut spot: crate::Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.locks = crate::from_json(br#"[{"line":[],"strategy":{"bet:10":1}}]"#)?;
    let solved = Tree::new(spot)?.solve()?;
    let mut hand = Hand::against_locked_opponent(solved.into(), 42)?;
    let v = hand.view();
    assert_eq!((v.hero, v.phase), (1, Phase::Opponent));
    assert!(v.choices.is_empty() && v.history.is_empty());
    hand.advance()?;
    let v = hand.view();
    assert_eq!((v.phase, v.price, v.pot), (Phase::Hero, 10., 20.));
    // Queens beat the threes and lose to the kings. Both bet the pot.
    assert_eq!(hand.choose("call")?.chosen_ev, 5.);
    assert!(matches!(hand.view().phase, Phase::Showdown { .. }));
    Ok(())
}
