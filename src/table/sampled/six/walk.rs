//! Full action traversal on a frozen batch, with exact partial pruning.
use super::super::{Cell, plan::Branch};
use super::{ACTIONS, COMBOS, Class, Coverage, Opening, SEATS, Showdown};
use crate::table::deals::sample::Sample;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) struct Layout<'a> {
    pub opening: &'a Opening,
    pub branches: &'a [Branch],
    pub by_node: &'a [usize],
    pub classes: &'a [u8; COMBOS],
    pub bits: &'a [u16; COMBOS],
    pub initial: Option<&'a super::reach::Reach>,
}

pub(super) struct Lane {
    pub delta: Vec<f64>,
    coverage: Vec<Coverage>,
    seen: Vec<u16>,
    dealt: Vec<[u32; SEATS]>,
}
impl Lane {
    pub fn bytes(rows: usize, cells: usize, hands: usize) -> usize {
        size_of::<Self>()
            + hands * size_of::<[u32; SEATS]>()
            + cells * size_of::<f64>()
            + rows * (size_of::<Coverage>() + size_of::<u16>())
    }
    pub fn new(rows: usize, cells: usize, hands: usize) -> Self {
        Self {
            delta: vec![0.; cells],
            coverage: vec![Coverage::default(); rows],
            seen: vec![0; rows],
            dealt: vec![[0; SEATS]; hands],
        }
    }
    pub fn visit(
        &mut self,
        layout: &Layout,
        cells: &[Cell],
        deals: &[Sample],
        cancel: &AtomicBool,
    ) -> bool {
        self.delta.fill(0.);
        for deal in deals {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            let mut hand = [0; SEATS];
            let mut bits = [0; SEATS];
            for (seat, &id) in deal.combos().iter().enumerate() {
                let h = layout.classes[id as usize] as usize;
                hand[seat] = h;
                bits[seat] = layout.bits[id as usize];
                // Count all dealt cards, even on paths pruned below.
                self.dealt[h][seat] += 1;
            }
            let reach = layout.initial.map_or([1.; SEATS], |prior| {
                std::array::from_fn(|seat| prior.0[seat][hand[seat]])
            });
            let showdown = layout.opening.showdown(deal.ranks().try_into().unwrap());
            Walk {
                branches: layout.branches,
                by_node: layout.by_node,
                weight: 1.,
                cells,
                hand,
                bits,
                showdown,
            }
            .value(self, layout.branches[0].node, reach);
        }
        true
    }

    pub fn flop(
        &mut self,
        plan: &super::flop::Plan,
        branches: &[Branch],
        by_node: &[usize],
        cells: &[Cell],
        deals: &[super::flop::Deal],
        cancel: &AtomicBool,
    ) -> bool {
        self.delta.fill(0.);
        for d in deals {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            let hand = d.hands.map(usize::from);
            for (seat, &id) in hand.iter().enumerate() {
                self.dealt[id][seat] += 1;
            }
            Walk {
                branches,
                by_node,
                weight: d.weight,
                cells,
                hand,
                bits: [1; SEATS],
                showdown: plan.showdown(d.ranks),
            }
            .value(self, 0, [1.; SEATS]);
        }
        true
    }

    pub fn report(lanes: &[Self], cells: &[Cell], b: &Branch, h: usize) -> Class {
        let mut coverage = Coverage::default();
        let mut seen = 0;
        for lane in lanes {
            let count = lane.coverage[b.row + h];
            coverage.dealt += lane.dealt[h][b.actor];
            coverage.counterfactual += count.counterfactual;
            coverage.reached += count.reached;
            seen |= lane.seen[b.row + h];
        }
        let at = b.start + h * b.len;
        let row = &cells[at..at + b.len];
        let denom: f64 = row.iter().map(|c| c.sum).sum();
        let mut mix = [0.; ACTIONS];
        for (v, c) in mix.iter_mut().zip(row) {
            *v = if seen == 0 {
                1. / b.len as f64
            } else {
                c.sum / denom
            };
        }
        Class {
            coverage,
            seen,
            len: b.len as u8,
            mix,
        }
    }
}

struct Walk<'a> {
    branches: &'a [Branch],
    by_node: &'a [usize],
    weight: f64,
    cells: &'a [Cell],
    hand: [usize; SEATS],
    bits: [u16; SEATS],
    showdown: Showdown<'a>,
}

impl Walk<'_> {
    fn value(&self, lane: &mut Lane, i: usize, reach: [f64; SEATS]) -> [f64; SEATS] {
        let Some(b) = self.branches.get(self.by_node[i]) else {
            return self.showdown.net(i).unwrap().map(|v| v as f64);
        };
        let a = b.actor;
        let at = b.start + self.hand[a] * b.len;
        let mut value = [0.; SEATS];
        let mut chosen = [0.; ACTIONS];
        for (j, choice) in chosen[..b.len].iter_mut().enumerate() {
            let p = self.cells[at + j].policy;
            let mut next = reach;
            next[a] *= p;
            if p == 0. {
                // Only this actor still has positive opponent reach below.
                *choice = self.single(lane, b.first + j, next, a);
                continue;
            }
            let child = self.value(lane, b.first + j, next);
            for (v, x) in value.iter_mut().zip(child) {
                *v += p * x;
            }
            *choice = child[a];
        }
        self.update(lane, b, reach, value[a], chosen);
        value
    }

    fn single(&self, lane: &mut Lane, i: usize, reach: [f64; SEATS], hero: usize) -> f64 {
        let Some(b) = self.branches.get(self.by_node[i]) else {
            return self.showdown.net(i).unwrap()[hero] as f64;
        };
        let a = b.actor;
        let at = b.start + self.hand[a] * b.len;
        let mut value = 0.;
        let mut chosen = [0.; ACTIONS];
        for (j, choice) in chosen[..b.len].iter_mut().enumerate() {
            let p = self.cells[at + j].policy;
            // A second player's zero leaves every seat with a zero
            // opponent. The original actor still needs all their choices.
            if a != hero && p == 0. {
                continue;
            }
            let mut next = reach;
            next[a] *= p;
            *choice = self.single(lane, b.first + j, next, hero);
            value += p * *choice;
        }
        if a == hero {
            self.update(lane, b, reach, value, chosen);
        }
        value
    }

    fn update(
        &self,
        lane: &mut Lane,
        b: &Branch,
        reach: [f64; SEATS],
        value: f64,
        chosen: [f64; ACTIONS],
    ) {
        let a = b.actor;
        let others: f64 = reach[..a].iter().chain(&reach[a + 1..]).product();
        if others > 0. {
            let h = self.hand[a];
            let at = b.start + h * b.len;
            let count = &mut lane.coverage[b.row + h];
            count.counterfactual += 1;
            count.reached += u32::from(reach[a] > 0.);
            lane.seen[b.row + h] |= self.bits[a];
            for (delta, x) in lane.delta[at..at + b.len].iter_mut().zip(chosen) {
                *delta += self.weight * others * (x - value);
            }
        }
    }
}
