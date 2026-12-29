use super::{Choice, Plan, Report, Sample};
use crate::table::{MAX_SEATS, heads_up::CLASSES};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

struct Lane {
    reach: Vec<[f64; MAX_SEATS]>,
    samples: Vec<u32>,
    // One value per (seat, own hand, public leaf), summed over hidden worlds.
    payoffs: Vec<f64>,
}

pub(super) struct Fit {
    lanes: Vec<Lane>,
    offset: [usize; MAX_SEATS + 1],
}

impl Fit {
    pub fn new(plan: &Plan, ranges: &[Vec<(u16, f32)>]) -> Self {
        let mut offset = [0; MAX_SEATS + 1];
        let mut hands = 0;
        for (seat, r) in ranges.iter().enumerate() {
            hands += if plan.classes.is_some() {
                CLASSES
            } else {
                r.len()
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

    pub fn add(
        &mut self,
        plan: &Plan,
        profile: &Report,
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
                    let seats = deal.combos().len();
                    let mut hand = [0; MAX_SEATS];
                    for (seat, &id) in deal.combos().iter().enumerate() {
                        hand[seat] = plan.local[seat][id as usize];
                    }
                    for (b, d) in plan.branches.iter().zip(&profile.decisions) {
                        let h = hand[b.actor];
                        let parent = lane.reach[b.node];
                        lane.samples[b.row + h] += u32::from(parent[b.actor] > 0.);
                        // Each seat can change all its own decisions, including
                        // edges that had zero probability in the trained profile.
                        for (a, p) in d.hands[h].strategy.iter().enumerate() {
                            let child = &mut lane.reach[b.first + a];
                            for i in 0..seats {
                                child[i] = if i == b.actor {
                                    parent[i]
                                } else {
                                    parent[i] * p
                                };
                            }
                        }
                    }
                    let policy = plan.policy_ids(deal, hand);
                    for (l, (leaf, net)) in plan.settlements(deal).enumerate() {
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
                    fit_samples: self.lanes.iter().map(|lane| lane.samples[row]).sum(),
                    class_samples: None,
                    action: None,
                });
            }
        }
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
                for (b, d) in plan.branches.iter().zip(&profile.decisions).rev() {
                    let children = &value[b.first..b.first + b.len];
                    // Opponent probabilities are already in the leaf sums.
                    value[b.node] = if b.actor != seat {
                        children.iter().sum()
                    } else {
                        let samples: u32 = members
                            .iter()
                            .map(|&i| choices[b.row + i].fit_samples)
                            .sum();
                        let mut best = 0;
                        for a in 1..b.len {
                            if children[a] > children[best] {
                                best = a;
                            }
                        }
                        for &i in members {
                            let choice = &mut choices[b.row + i];
                            choice.class_samples = plan.classes.as_ref().map(|_| samples);
                            choice.action = (samples > 0).then_some(d.actions[best]);
                        }
                        // Without opponent reach every child sum is zero.
                        // Leave the original strategy in place on test deals.
                        children[best]
                    };
                }
            }
        }
        Some(choices)
    }
}
