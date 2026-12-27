use super::{Seat, plan::Plan};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Default)]
pub(super) struct Cell {
    regret: f64,
    sum: f64,
    pub own: f64,
    pub mass: f64,
    pub ev: f64,
}

// Scratch for one hand across the public tree. Only opponent reach varies
// between compatible deals. Values already include chance and opponent reach.
#[derive(Clone, Copy, Default)]
pub(super) struct Flow {
    opponent: f64,
    own: f64,
    mass: f64,
    ev: f64,
    best: f64,
}

pub(super) struct Job {
    pub seat: usize,
    pub combo: u16,
    pub base: usize,
    pub deals: Vec<usize>,
    pub cells: Vec<Cell>,
    pub value: Seat,
}

#[derive(Clone, Copy)]
struct Discount {
    positive: f64,
    average: f64,
}

impl Plan {
    pub fn sweep(
        &self,
        jobs: &mut [Job],
        policy: &mut [f64],
        scratch: &mut [Vec<Flow>],
        round: Option<u32>,
        cancel: &AtomicBool,
    ) -> Option<()> {
        // Freeze every hand's policy before updating any regrets.
        for job in jobs.iter() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            for b in self.branches.iter().filter(|b| b.seat == job.seat) {
                let start = job.base + b.column;
                let p = &mut policy[start..start + b.len];
                let mut total = 0.;
                for (v, c) in p.iter_mut().zip(&job.cells[b.column..]) {
                    *v = if round.is_some() {
                        c.regret.max(0.)
                    } else {
                        c.sum
                    };
                    total += *v;
                }
                if total > 0. {
                    for v in p {
                        *v /= total;
                    }
                } else {
                    p.fill(1. / b.len as f64);
                }
            }
        }
        let discount = round.map(|round| {
            let t = f64::from(round);
            Discount {
                positive: 1. / (1. + t.powf(-1.5)),
                average: (t / (t + 1.)).powi(3),
            }
        });
        // Each job owns disjoint regrets. Its deal order is independent of
        // the pool size, as is the final reduction over jobs.
        let chunk = jobs.len().div_ceil(scratch.len());
        jobs.par_chunks_mut(chunk)
            .zip(scratch.par_iter_mut())
            .try_for_each(|(batch, flow)| {
                for job in batch {
                    job.visit(self, policy, flow, discount, cancel)?;
                }
                Some(())
            })
    }
}

impl Job {
    fn visit(
        &mut self,
        plan: &Plan,
        policy: &[f64],
        flow: &mut [Flow],
        discount: Option<Discount>,
        cancel: &AtomicBool,
    ) -> Option<()> {
        flow.fill(Flow::default());
        flow[0].own = 1.;
        for &id in &self.deals {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let world = &plan.worlds[id];
            flow[0].opponent = world.probability;
            for b in &plan.branches {
                let hero = b.seat == self.seat;
                let parent = flow[b.node];
                let start = world.base[b.seat] + b.column;
                if hero {
                    flow[b.node].mass += parent.opponent;
                }
                for (child, &p) in flow[b.first..b.first + b.len]
                    .iter_mut()
                    .zip(&policy[start..])
                {
                    child.opponent = if hero {
                        parent.opponent
                    } else {
                        parent.opponent * p
                    };
                    child.own = if hero { parent.own * p } else { parent.own };
                }
            }
            let base = id * plan.leaves.len() * plan.seats;
            for (&leaf, values) in plan
                .leaves
                .iter()
                .zip(plan.payoff[base..].chunks_exact(plan.seats))
            {
                flow[leaf].ev += flow[leaf].opponent * values[self.seat];
            }
        }

        // All hidden hands and boards have now been summed. At opponent
        // nodes simply add children, whose values include the edge probability.
        let mut gain = 0.;
        if discount.is_none() {
            for &leaf in &plan.leaves {
                flow[leaf].best = flow[leaf].ev;
            }
        }
        for b in plan.branches.iter().rev() {
            let children = &flow[b.first..b.first + b.len];
            let (ev, best) = if b.seat == self.seat {
                let start = self.base + b.column;
                let probs = &policy[start..start + b.len];
                let ev = children
                    .iter()
                    .zip(probs)
                    .map(|(q, p)| q.ev * p)
                    .sum::<f64>();
                let own = flow[b.node].own;
                let cells = &mut self.cells[b.column..b.column + b.len];
                if let Some(d) = discount {
                    for ((c, q), &p) in cells.iter_mut().zip(children).zip(probs) {
                        let keep = if c.regret > 0. { d.positive } else { 0.5 };
                        c.regret = c.regret * keep + (q.ev - ev);
                        c.sum = c.sum * d.average + own * p;
                    }
                    (ev, 0.)
                } else {
                    let best = children
                        .iter()
                        .map(|q| q.best)
                        .fold(f64::NEG_INFINITY, f64::max);
                    for ((c, q), &p) in cells.iter_mut().zip(children).zip(probs) {
                        c.own = own;
                        c.mass = flow[b.node].mass;
                        c.ev = q.ev;
                        // Local losses telescope to BR minus profile EV, without
                        // subtracting two nearly equal root totals.
                        gain += own * p * (best - q.best);
                    }
                    (ev, best)
                }
            } else {
                (
                    children.iter().map(|q| q.ev).sum(),
                    children.iter().map(|q| q.best).sum(),
                )
            };
            flow[b.node].ev = ev;
            flow[b.node].best = best;
        }
        self.value = Seat {
            ev: flow[0].ev,
            best_response_ev: flow[0].best,
            gain,
        };
        Some(())
    }
}
