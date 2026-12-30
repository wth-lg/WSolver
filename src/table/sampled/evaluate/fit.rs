use super::{Choice, Frozen, Plan, Report, Sample};
use crate::table::{MAX_SEATS, heads_up::CLASSES};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

struct Lane {
    reach: Vec<[f64; MAX_SEATS]>,
    samples: Vec<u32>,
    // One value per (seat, own hand, public leaf), summed over hidden worlds.
    payoffs: Vec<f64>,
}

pub(in crate::table::sampled) struct Fit {
    lanes: Vec<Lane>,
    offset: [usize; MAX_SEATS + 1],
}

impl Fit {
    pub fn new(plan: &Plan, widths: impl Iterator<Item = usize>) -> Self {
        let mut offset = [0; MAX_SEATS + 1];
        let mut hands = 0;
        for (seat, width) in widths.enumerate() {
            hands += if plan.classes.is_some() {
                CLASSES
            } else {
                width
            };
            offset[seat + 1] = hands;
        }
        let lanes = (0..plan.lanes)
            .map(|_| Lane {
                reach: vec![[1.; MAX_SEATS]; plan.tree.node_count()],
                samples: vec![0; plan.rows],
                payoffs: vec![0.; hands * plan.leaves.len()],
            })
            .collect();
        Self { lanes, offset }
    }

    pub fn add<F: Frozen>(
        &mut self,
        plan: &Plan,
        profile: &F,
        deals: &[Sample],
        cancel: &AtomicBool,
    ) -> bool {
        // Partition by proposal order, independent of the pool size.
        let chunk = deals.len().div_ceil(plan.lanes);
        self.lanes
            .par_iter_mut()
            .zip(deals.par_chunks(chunk))
            .all(|(lane, part)| {
                for deal in part {
                    if cancel.load(Ordering::Relaxed) {
                        return false;
                    }
                    let seats = F::FIXED_SEATS.unwrap_or(deal.combos().len());
                    debug_assert_eq!(seats, deal.combos().len());
                    let mut hand = [0; MAX_SEATS];
                    for (seat, &id) in deal.combos().iter().enumerate() {
                        hand[seat] = plan.local[seat][id as usize];
                    }
                    if let Some(weight) = profile.root_weight(&hand[..seats]) {
                        let root = plan.branches[0].node;
                        lane.reach[root] = [weight; MAX_SEATS];
                    }
                    for (i, b) in plan.branches.iter().enumerate() {
                        let h = hand[b.actor];
                        let parent = lane.reach[b.node];
                        lane.samples[b.row + h] += u32::from(parent[b.actor] > 0.);
                        // Each seat can change all its own decisions, including
                        // edges that had zero probability in the trained profile.
                        for (a, p) in profile.strategy(i, h).iter().enumerate() {
                            let child = &mut lane.reach[b.first + a];
                            // Scale contiguous lanes, then omit the actor’s own action.
                            for i in 0..seats {
                                child[i] = parent[i] * p;
                            }
                            child[b.actor] = parent[b.actor];
                        }
                    }
                    let policy = plan.policy_ids(deal, hand);
                    for (l, (leaf, net)) in profile.settlements(plan, deal).enumerate() {
                        for i in 0..seats {
                            let base = (self.offset[i] + policy[i]) * plan.leaves.len();
                            lane.payoffs[base + l] += lane.reach[leaf][i] * net[i] as f64;
                        }
                    }
                }
                true
            })
    }

    pub fn select(self, plan: &Plan, profile: &Report, cancel: &AtomicBool) -> Option<Vec<Choice>> {
        let mut choices = Vec::with_capacity(plan.rows);
        for d in &profile.decisions {
            for h in &d.hands {
                let row = choices.len();
                choices.push(Choice {
                    node: d.node,
                    actor: d.actor,
                    combo: h.combo,
                    training: h.coverage,
                    fit_samples: self.samples(row),
                    class_samples: None,
                    action: None,
                });
            }
        }
        self.select_columns(plan, cancel, |index, members, best| {
            let row = plan.branches[index].row;
            let samples: u32 = members.iter().map(|&i| choices[row + i].fit_samples).sum();
            for &i in members {
                let c = &mut choices[row + i];
                c.class_samples = plan.classes.as_ref().map(|_| samples);
                c.action = (samples > 0).then_some(profile.decisions[index].actions[best]);
            }
        })?;
        Some(choices)
    }

    pub fn samples(&self, row: usize) -> u32 {
        self.lanes.iter().map(|lane| lane.samples[row]).sum()
    }

    // Pool suits only when the fit has more observation rows than
    // policy rows. Give the caller the chosen column and its members.
    pub fn select_columns(
        &self,
        plan: &Plan,
        cancel: &AtomicBool,
        mut assign: impl FnMut(usize, &[usize], usize),
    ) -> Option<()> {
        let mut value = vec![0.; plan.tree.node_count()];
        for seat in 0..plan.local.len() {
            let hands = self.offset[seat + 1] - self.offset[seat];
            // Pool only the responder's private hands. Public histories,
            // opponent actions and settlements retain physical card removal.
            let mut groups = Vec::new();
            if let Some(classes) = &plan.classes {
                groups.resize_with(CLASSES, || Vec::with_capacity(12));
                for (id, &class) in classes.iter().enumerate() {
                    groups[class as usize].push(plan.local[seat][id]);
                }
            }
            for h in 0..hands {
                let members = groups
                    .get(h)
                    .map_or(std::slice::from_ref(&h), Vec::as_slice);
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                let base = (self.offset[seat] + h) * plan.leaves.len();
                for (l, &leaf) in plan.leaves.iter().enumerate() {
                    value[leaf] = self.lanes.iter().map(|lane| lane.payoffs[base + l]).sum();
                }
                for (index, b) in plan.branches.iter().enumerate().rev() {
                    let children = &value[b.first..b.first + b.len];
                    // Opponent probabilities are already in the leaf sums.
                    value[b.node] = if b.actor != seat {
                        children.iter().sum()
                    } else {
                        let mut best = 0;
                        for a in 1..b.len {
                            if children[a] > children[best] {
                                best = a;
                            }
                        }
                        assign(index, members, best);
                        // Without opponent reach every child sum is zero.
                        // Leave the original strategy in place on test deals.
                        children[best]
                    };
                }
            }
        }
        Some(())
    }
}
