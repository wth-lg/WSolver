use super::*;
use crate::desktop::model::{Compact, Limits, menus::Menus};
use chop_solver::range::parse_range;
use std::{collections::HashSet, sync::atomic::AtomicBool};

pub(super) struct Preview {
    pub setup: Setup,
    pub pairs: usize,
    pub blocked: [usize; 2],
    pub opening: String,
    pub bytes: usize,
}

pub(super) fn prepare(
    start: &Start,
    ranges: [String; 2],
    memory_mib: usize,
    stop: &AtomicBool,
) -> Result<Preview, String> {
    // The general range parser permits overrides. Require one explicit weight
    // per combo here, including zero weights and hands blocked by the board.
    for (side, text) in ["OOP", "IP"].into_iter().zip(&ranges) {
        let mut seen = HashSet::new();
        for item in text.split(',') {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let hand = item.split_once(':').map_or(item, |(h, _)| h).trim();
            if hand.is_empty() {
                return Err(format!(
                    "Enter {side} hands separated by commas. Leave no entry empty."
                ));
            }
            for combo in parse_range(hand, &[]).map_err(|e| format!("{side} range: {e}"))? {
                if !seen.insert(combo.cards) {
                    return Err(format!(
                        "The {side} range repeats a hand. List each combination only once."
                    ));
                }
            }
        }
    }
    let [oop, ip] = ranges;
    let draft = start.study(&oop, &ip, memory_mib, stop)?;
    let s = draft.tree.spot();
    // Simple sizes would reintroduce betting on the turn and river.
    let mut menus = Menus::new(0, "50");
    menus.cap = s.raise_cap;
    menus.threshold = (s.allin_threshold * 100.).round() as u8;
    for seat in menus.streets[1..].iter_mut().flatten().flatten() {
        seat.bets.clear();
    }
    let setup = Setup {
        board: s.board.clone(),
        pot: chips(s.pot),
        stack: chips(s.stack),
        oop,
        ip,
        bets: "50".into(),
        menus: Some(Box::new(menus)),
        threads: s.threads.to_string(),
        target: s.target_exploitability.to_string(),
        limits: Limits {
            max_iterations: s.max_iterations,
            max_seconds: s.max_seconds.ok_or("Missing time limit.")? as u32,
            max_memory_mb: s.max_memory_mb as u32,
            storage: crate::desktop::model::Storage::F32,
            isomorphism: s.isomorphism,
            compact: Some(Compact::Stock),
        },
        line: Vec::new(),
    };
    let tree = setup.study_tree()?;
    if tree.spot().lines != s.lines || tree.spot().pot != s.pot || tree.spot().stack != s.stack {
        return Err("Study could not match this flop and its prices.".into());
    }
    Ok(Preview {
        setup,
        pairs: draft.compatible_pairs,
        blocked: draft.blocked,
        opening: action(&tree.decisions()[0].choices[1].action, 1).0,
        bytes: draft.quote.with_reports_bytes,
    })
}
