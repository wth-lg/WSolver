//! Two independent ranges stay factored. Sum only compatible deals for the
//! receipt. Study applies the same blockers when it combines the factors.
use super::Flop;
use chop_solver::{
    cards::{card_name, parse_board},
    equity::combo_cards,
};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::table::sampled::Report;

pub(crate) struct Reach {
    pub ranges: [String; 2],
    pub counts: [usize; 2],
    pub starting: [usize; 2],
    pub legal: usize,
    pub positive: usize,
    pub probability: f64,
}

struct Combo {
    id: u16,
    mask: u64,
    prior: f64,
    weight: f64,
    paired: bool,
}

impl Flop {
    /// The caller retains the immutable report checked by the pricing chart.
    pub fn reach(&self, report: &Report, stop: &AtomicBool) -> Result<Reach, String> {
        let board = parse_board(&self.board)?
            .into_iter()
            .fold(0u64, |mask, c| mask | 1 << c);
        let source = report.next_sampler()?;
        let mut rows: [Vec<Combo>; 2] = std::array::from_fn(|seat| {
            source.ranges()[seat]
                .iter()
                .map(|&(id, w)| {
                    let [a, b] = combo_cards(id.into());
                    let mask = (1u64 << a) | (1u64 << b);
                    let prior = if mask & board == 0 { f64::from(w) } else { 0. };
                    Combo {
                        id,
                        mask,
                        prior,
                        weight: prior,
                        paired: false,
                    }
                })
                .collect()
        });
        for &(node, seat, action) in &self.line {
            let policy = report
                .decisions
                .iter()
                .find(|d| d.node == node && d.actor == seat)
                .ok_or("Missing policy on the recorded line.")?;
            let slot = policy
                .actions
                .iter()
                .position(|&a| a == action)
                .ok_or("Missing recorded action.")?;
            let [active, other] = rows.get_disjoint_mut([seat, 1 - seat]).unwrap();
            for (c, hand) in active.iter_mut().zip(&policy.hands) {
                if c.weight == 0. {
                    continue;
                }
                if hand.coverage.counterfactual == 0 {
                    if other.iter().any(|h| h.weight > 0. && h.mask & c.mask == 0) {
                        let [a, b] = combo_cards(c.id.into()).map(card_name);
                        return Err(format!(
                            "No training support for {a}{b} on this line. Change the starting ranges and price again."
                        ));
                    }
                    c.weight = 0.;
                    continue;
                }
                let p = hand.strategy[slot];
                c.weight *= p;
                if p > 0. && !c.weight.is_normal() {
                    return Err("A positive action weight is too small.".into());
                }
            }
        }
        let [left, right] = &mut rows;
        let (mut legal, mut positive) = (0, 0);
        let (mut prior, mut mass) = (0., 0.);
        for a in left.iter_mut().filter(|c| c.prior > 0.) {
            if stop.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            for b in right
                .iter_mut()
                .filter(|c| c.prior > 0. && c.mask & a.mask == 0)
            {
                legal += 1;
                prior += a.prior * b.prior;
                if a.weight > 0. && b.weight > 0. {
                    a.paired = true;
                    b.paired = true;
                    positive += 1;
                    mass += a.weight * b.weight;
                }
            }
        }
        if legal == 0 {
            return Err("No two hands fit together on this flop.".into());
        }
        if positive == 0 {
            return Err(
                "The model never takes this line on this flop. Change the ranges and price again."
                    .into(),
            );
        }
        let mut ranges = [String::new(), String::new()];
        let mut counts = [0, 0];
        for (i, hands) in rows.iter().enumerate() {
            let live = hands.iter().filter(|c| c.paired);
            let max = live.clone().map(|c| c.weight).fold(0., f64::max);
            for c in live {
                let weight = (c.weight / max) as f32;
                if !weight.is_normal() {
                    return Err("Study cannot preserve a positive hand weight.".into());
                }
                let [a, b] = combo_cards(c.id.into()).map(card_name);
                if counts[i] > 0 {
                    ranges[i].push(',');
                }
                ranges[i].push_str(&format!("{a}{b}:{weight}"));
                counts[i] += 1;
            }
        }
        Ok(Reach {
            ranges,
            starting: rows.each_ref().map(Vec::len),
            counts,
            legal,
            positive,
            probability: mass / prior,
        })
    }
}
