use super::{Coverage, Plan};
use crate::table::{MAX_SEATS, deals::sample::Sample};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Default)]
pub(super) struct Cell {
    pub regret: f64,
    pub sum: f64,
    pub(super) policy: f64,
    sequence: f64,
}

impl Cell {
    // Parents precede children. The last action by this actor already
    // contains the product of all their prior action probabilities.
    pub(super) fn freeze(branches: &[super::plan::Branch], cells: &mut [Cell], t: f64) {
        for b in branches {
            if b.len == 2 {
                // The most common menu is check/bet or fold/call.
                // Preserve both divisions and the parent's reach.
                let (before, rest) = cells.split_at_mut(b.start);
                let (pairs, _) = rest[..2 * b.hands].as_chunks_mut::<2>();
                for (h, [left, right]) in pairs.iter_mut().enumerate() {
                    let own = b
                        .previous
                        .map_or(1., |(offset, stride)| before[offset + h * stride].sequence);
                    let x = left.regret.max(0.);
                    let y = right.regret.max(0.);
                    let sum = x + y;
                    (left.policy, right.policy) = if sum > 0. {
                        (x / sum, y / sum)
                    } else {
                        (0.5, 0.5)
                    };
                    left.sequence = own * left.policy;
                    right.sequence = own * right.policy;
                    left.sum += t * left.sequence;
                    right.sum += t * right.sequence;
                }
                continue;
            }
            for h in 0..b.hands {
                let own = b
                    .previous
                    .map_or(1., |(offset, stride)| cells[offset + h * stride].sequence);
                let start = b.start + h * b.len;
                let row = &mut cells[start..start + b.len];
                let sum: f64 = row.iter().map(|c| c.regret.max(0.)).sum();
                for c in row {
                    c.policy = if sum > 0. {
                        c.regret.max(0.) / sum
                    } else {
                        1. / b.len as f64
                    };
                    c.sequence = own * c.policy;
                    c.sum += t * c.sequence;
                }
            }
        }
    }
}

pub(super) struct Lane {
    pub delta: Vec<f64>,
    pub coverage: Vec<Coverage>,
    // Reuse a single public tree for every deal. Forward entries hold
    // each seat's reach, overwritten by expected net ticks on the way back.
    flow: Vec<[f64; MAX_SEATS]>,
}

impl Lane {
    pub fn new(plan: &Plan) -> Self {
        Self {
            delta: vec![0.; plan.cells],
            coverage: vec![Coverage::default(); plan.rows],
            flow: vec![[0.; MAX_SEATS]; plan.tree.node_count()],
        }
    }

    pub fn visit(
        &mut self,
        plan: &Plan,
        cells: &[Cell],
        deals: &[Sample],
        cancel: &AtomicBool,
    ) -> bool {
        self.delta.fill(0.);
        for deal in deals {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            let seats = deal.combos().len();
            let mut hand = [0; MAX_SEATS];
            for (seat, &combo) in deal.combos().iter().enumerate() {
                hand[seat] = plan.local[seat][combo as usize];
            }
            let policy = plan.policy_ids(deal, hand);
            self.flow[0] = [1.; MAX_SEATS];
            for b in &plan.branches {
                let reach = self.flow[b.node];
                let start = b.start + policy[b.actor] * b.len;
                for (child, c) in self.flow[b.first..b.first + b.len]
                    .iter_mut()
                    .zip(&cells[start..])
                {
                    *child = reach;
                    child[b.actor] *= c.policy;
                }
            }
            for &leaf in &plan.leaves {
                let result = plan
                    .tree
                    .node(leaf)
                    .unwrap()
                    .settle(deal.ranks())
                    .expect("terminal and sample have matching seat counts");
                self.flow[leaf] = result.net.map(|v| v as f64);
            }
            for b in plan.branches.iter().rev() {
                let seat = b.actor;
                let h = policy[seat];
                let reach = self.flow[b.node];
                // Exclude own reach without dividing by a possibly zero probability.
                let others: f64 = reach[..seat]
                    .iter()
                    .chain(&reach[seat + 1..seats])
                    .product();
                let count = &mut self.coverage[b.row + hand[seat]];
                count.dealt += 1;
                count.counterfactual += u32::from(others > 0.);
                count.reached += u32::from(others > 0. && reach[seat] > 0.);

                let start = b.start + h * b.len;
                let children = &self.flow[b.first..b.first + b.len];
                let mut value = [0.; MAX_SEATS];
                for (child, c) in children.iter().zip(&cells[start..]) {
                    for (v, q) in value[..seats].iter_mut().zip(child) {
                        *v += c.policy * q;
                    }
                }
                // The sampler already drew the full weighted chance event.
                for (delta, child) in self.delta[start..].iter_mut().zip(children) {
                    *delta += others * (child[seat] - value[seat]);
                }
                self.flow[b.node] = value;
            }
        }
        true
    }
}
