//! Replay a Study decision on a board drawn before either player acts.
//! The public line is fixed, so this is not a sample of full game histories.

use super::{Random, Solved, check_target, solve_like};
use crate::Spot;
use chop_solver::{
    cards::{Card, card_name, parse_board},
    equity::{COMBOS, combo_index},
    range::{Combo, parse_range},
};

/// Redraw the flop or just the last card of a turn or river. A repeat is legal.
/// Both original range strings are filtered against only the retained prefix.
/// The temporary private cards used for removal never become the playing hands.
pub fn draw(spot: &Spot, seed: u64) -> Result<Vec<Card>, &'static str> {
    if !spot.locks.is_empty() {
        return Err("Remove strategy locks in Study before changing the board.");
    }
    if !spot.after.is_empty() {
        return Err("Start from a full street in Study to change the board.");
    }
    let mut board = parse_board(&spot.board).map_err(|_| "Invalid public board.")?;
    let count = board.len();
    board.truncate(match count {
        3 => 0,
        4 | 5 => count - 1,
        _ => return Err("Choose a flop, turn or river in Study."),
    });
    let range = |text: &str| parse_range(text, &board).map_err(|_| "Invalid starting range.");
    let oop = range(&spot.oop_range)?;
    let ip = range(&spot.ip_range)?;
    let mut random = Random(seed);
    let a = oop[random
        .pick(masses(&oop, &ip).into_iter())
        .map_err(|_| "No compatible starting hands. Check both ranges in Study.")?];
    let b = ip[random.pick(ip.iter().map(|h| compatible(h, &a)))?];
    while board.len() < count {
        board.push(random.card(&board, &[a.cards, b.cards])?);
    }
    Ok(board)
}

fn compatible(hand: &Combo, other: &Combo) -> f64 {
    if hand.overlaps(other) {
        0.
    } else {
        f64::from(hand.weight)
    }
}

// Marginalize the product of the two weights without building a pair table.
// Subtracting the two blocked sums removes the identical combo twice.
fn masses(oop: &[Combo], ip: &[Combo]) -> Vec<f64> {
    let mut total = 0.;
    let mut held = [0.; 52];
    let mut same = [0.; COMBOS];
    for h in ip {
        let [a, b] = h.cards;
        let w = f64::from(h.weight);
        total += w;
        held[a as usize] += w;
        held[b as usize] += w;
        same[combo_index(a, b)] = w;
    }
    oop.iter()
        .map(|h| {
            let [a, b] = h.cards;
            let mut live = total - held[a as usize] - held[b as usize] + same[combo_index(a, b)];
            // As in Solved::distribution, don't lose tiny legal weights to cancellation.
            if live < total * 0.01 {
                live = ip.iter().map(|g| compatible(g, h)).sum();
            }
            f64::from(h.weight) * live
        })
        .collect()
}

/// Solve once with Study's menus, limits and method. Run on a worker.
/// Pass the returned solution and its own decision index to [super::Hand::new]
/// with an independent seed to condition the deal on the line. Never redraw
/// automatically when a line is unavailable or the solve misses its target.
pub fn solve(source: &Solved, index: usize, seed: u64) -> Result<(Solved, usize), &'static str> {
    check_target(source)?;
    let mut spot = source.tree().spot().clone();
    let board = draw(&spot, seed)?;
    let line = &source
        .distribution(index)
        .map_err(|_| "Invalid Study decision or deal weights.")?
        .ok_or("No legal deal reaches this decision in Study.")?
        .decision
        .line;
    spot.board = board
        .into_iter()
        .map(card_name)
        .collect::<Vec<_>>()
        .join(" ");
    let solved = solve_like(source, spot)?;
    let next = solved
        .tree()
        .decision(line)
        .map_err(|_| "The exact Study line is missing on this board.")?
        .index;
    solved
        .distribution(next)
        .map_err(|_| "Invalid deal weights on the new board.")?
        .ok_or("No legal deal reaches the Study line on this board.")?;
    Ok((solved, next))
}

#[test]
fn rare_compatible_hands_survive_card_removal() {
    let mut spot: Spot = crate::from_json(crate::DEMO.as_bytes()).unwrap();
    spot.oop_range = "AsAd:1e-30".into();
    spot.ip_range = "AsAd,AsKs,AdKd".into();
    assert!(draw(&spot, 1).is_err());
    spot.ip_range.push_str(",AhAc:1e-30");
    for seed in 0..64 {
        let board = draw(&spot, seed).unwrap();
        assert!(board[4] < 48); // Both players must hold aces.
        assert_eq!(board, draw(&spot, seed).unwrap());
    }
}
