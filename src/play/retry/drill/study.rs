//! Project one decision from the same solved reports used by Study.
use super::*;
use crate::{
    navigation::{self, Solved, snapshot},
    postflop::update::{
        Method::{Predictive, Standard},
        Predictive as Predictor, Schedule,
    },
};
use chop_solver::{cards::parse_board, cells::Storage};

impl Drill {
    /// Select the acting hand from an unraked river Study by decision index.
    /// The exact report columns store street totals. Use [Question::cost]
    /// for the extra chips. This reads reach and prices without solving.
    pub fn study(solved: &Solved, index: usize, hand: [Card; 2]) -> Result<Self, String> {
        crate::play::check_target(solved)?;
        let tree = solved.tree();
        let spot = tree.spot();
        if !spot.locks.is_empty() {
            return Err("Practice requires a strategy without locks.".into());
        }
        let board = parse_board(&spot.board)?
            .try_into()
            .map_err(|_| "Select a river Study.")?;
        let dist = solved
            .distribution(index)?
            .ok_or("No legal deal reaches this decision.")?;
        let actor = dist.decision.player;
        let (row, h) = dist.hands[actor]
            .iter()
            .enumerate()
            .find(|(_, h)| h.combo.cards == hand || h.combo.cards == [hand[1], hand[0]])
            .ok_or("The acting range does not include this hand.")?;
        let node = &solved.solution().nodes[index];
        let combo = &node.combos[row];
        let prices = node
            .actions
            .iter()
            .enumerate()
            .map(|(i, &action)| {
                Ok(Price {
                    action,
                    frequency: combo.strategy[i],
                    ev: combo.ev[i].ok_or("Missing hand EV.")?,
                })
            })
            .collect::<Result<_, &'static str>>()?;
        let seats = [Seat::Oop, Seat::Ip];
        let mut line = Vec::new();
        for (i, key) in node.line.iter().enumerate() {
            let parent = tree.decision(&node.line[..i])?;
            line.push(Step {
                actor: seats[parent.player],
                action: parent.choice(key)?.action,
            });
        }
        let deal = Deal {
            actor: seats[actor],
            hand: h.combo.cards,
            board,
            start_pot: spot.pot,
            stack: spot.stack,
            line,
        };
        let support = StudySupport {
            line_probability: dist.probability,
            hand_reach: h.reach,
            deal_share: h.probability,
            native_i16: spot.storage == Storage::I16,
            setup: setup(solved, &dist),
        };
        Self::admit(Study {
            deal,
            prices,
            method: method(solved.method()),
            support,
            gap_pct: solved.solution().exploitability_pct,
            target_pct: spot.target_exploitability,
        })
        .map_err(String::from)
    }
}

// Fingerprint the compiled river game, independent of range spelling, hole
// order and optional reports. Navigation bounds both ranges and the tree.
fn setup(solved: &Solved, dist: &navigation::distribution::Distribution<'_>) -> u64 {
    let mut bytes = solved.tree().spot().max_iterations.to_le_bytes().to_vec();
    bytes.extend(solved.solution().iterations.to_le_bytes());
    for hands in &dist.hands {
        bytes.extend((hands.len() as u16).to_le_bytes());
        for h in hands {
            bytes.extend(h.combo.cards);
            bytes.extend(h.combo.weight.to_le_bytes());
        }
    }
    for node in solved.tree().decisions() {
        bytes.extend([node.line.len() as u8, node.choices.len() as u8]);
        for key in node.line.iter().chain(node.choices.iter().map(|c| &c.key)) {
            bytes.extend(key.as_bytes());
            bytes.push(0);
        }
    }
    snapshot::checksum(&bytes)
}

fn method(method: &navigation::Method) -> Method {
    let navigation::Method::Compact(info) = method else {
        return Method::Native;
    };
    match info.schedule {
        Standard(Schedule::Stock) => Method::Stock,
        Standard(Schedule::Hs15) => Method::Hs15,
        Standard(Schedule::Hs30) => Method::Hs30,
        Standard(Schedule::CfrPlus) => Method::CfrPlus,
        Standard(Schedule::DcfrPlus) => Method::DcfrPlus,
        Standard(Schedule::Dcfr) => Method::Dcfr,
        Predictive(Predictor::PcfrPlus) => Method::PcfrPlus,
        Predictive(Predictor::PdcfrPlus) => Method::PdcfrPlus,
        Predictive(Predictor::Half) => Method::Half,
    }
}
