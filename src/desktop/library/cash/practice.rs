mod view;
pub(super) use view::{Drill, cards, repeating, show};

use super::{Index, Item, Study};
use crate::desktop::model::Hand;
use chop_solver::cards::Card;
use std::sync::atomic::{AtomicBool, Ordering};

struct Question {
    item: &'static Item,
    board: [Card; 3],
    hand: Hand,
    class_mix: Option<[f64; 2]>,
    range_mix: Option<[f64; 2]>,
}

impl Question {
    fn draw(item: &'static Item, study: Study, unit: f64) -> Option<Self> {
        let tree = study.solved.tree();
        let bet = item.pot / 2.;
        let decision = tree.decision(&[format!("bet:{bet}")]).ok()?;
        let [fold, call] = decision.choices.as_slice() else {
            return None;
        };
        let node = study.decisions.into_iter().nth(decision.index)?;
        if decision.player != 1
            || fold.key != "fold"
            || call.key != "call"
            || call.action.amount != bet
            || node.actions != [fold.action, call.action]
            || node.missing_ev != 0.
            || node.line_probability <= 0.
        {
            return None;
        }
        // Study has already conditioned each share on both ranges, the bet and card removal.
        let total: f64 = node.hands.iter().map(|h| h.deal_share).sum();
        if !total.is_finite() || total <= 0. {
            return None;
        }
        let point = unit * total;
        let mut cumulative = 0.;
        let last = node.hands.len() - 1;
        let hand = node.hands.into_iter().enumerate().find_map(|(i, h)| {
            cumulative += h.deal_share;
            (point < cumulative || i == last).then_some(h)
        })?;
        // Keep only the two reach-weighted comparisons from this exact decision.
        let class_mix = node
            .cells
            .get(hand.cell())
            .and_then(|cell| cell.mix.as_slice().try_into().ok());
        Some(Self {
            class_mix,
            range_mix: node.mix.as_slice().try_into().ok(),
            item,
            board: study.board.try_into().ok()?,
            hand,
        })
    }
}

// SplitMix64. Shuffle first, then take one 53-bit draw per board in saved combo order.
pub(super) fn deal(
    index: &'static Index,
    mut boards: [usize; 4],
    mut seed: u64,
    cancel: &AtomicBool,
) -> Result<Drill, String> {
    let mut next = || {
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (seed ^ (seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    };
    for i in (1..boards.len()).rev() {
        let n = i as u64 + 1;
        let mut x = next();
        while x < n.wrapping_neg() % n {
            x = next();
        }
        boards.swap(i, (x % n) as usize);
    }
    boards
        .into_iter()
        .map(|row| {
            if cancel.load(Ordering::Relaxed) {
                return Err("Practice cancelled.".into());
            }
            let item = &index.items[row];
            let unit = (next() >> 11) as f64 / (1_u64 << 53) as f64;
            index
                .open(row)
                .ok()
                .and_then(|(_, study)| Question::draw(item, study, unit))
                .ok_or_else(|| {
                    format!(
                        "Couldn’t verify the hand prices on {}. No set was started.",
                        item.board
                    )
                })
        })
        .collect::<Result<_, _>>()
        .map(Drill::new)
}
