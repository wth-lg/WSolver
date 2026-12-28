use super::super::Sum;
use super::{Flow, Job, Metric, Payoffs, SCALE, Schedule, Seat, Step};
use crate::table::MAX_SIZES;
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy)]
struct Discount {
    positive: f64,
    average: f64,
}

impl Schedule {
    pub(super) fn sweep(
        &self,
        payoffs: &Payoffs,
        jobs: &mut [Job],
        policy: &mut [f64],
        buffers: &mut [Vec<Flow>],
        round: Option<u32>,
        cancel: &AtomicBool,
    ) -> Option<()> {
        let plan = payoffs.plan;
        // Freeze the whole policy before any job mutates its own regrets.
        for &step in &self.steps {
            let Step::Back { node, cell, .. } = step else {
                continue;
            };
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let (b, index) = plan.branch(node).unwrap();
            let cells = &jobs[b.slot / 4].cells[cell..];
            let target = &mut policy[b.cell..b.cell + index.starts.len() * b.width];
            for (p, row) in target
                .chunks_exact_mut(b.width)
                .zip(cells.chunks_exact(b.width))
            {
                let mut total = 0.;
                for (v, c) in p.iter_mut().zip(row) {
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
                    p.fill(1. / b.width as f64);
                }
            }
        }
        self.traverse(payoffs, jobs, policy, buffers, round, cancel)
    }

    pub(super) fn traverse(
        &self,
        payoffs: &Payoffs,
        jobs: &mut [Job],
        policy: &[f64],
        buffers: &mut [Vec<Flow>],
        round: Option<u32>,
        cancel: &AtomicBool,
    ) -> Option<()> {
        let discount = round.map(|r| {
            let t = f64::from(r);
            Discount {
                positive: 1. / (1. + t.powf(-1.5)),
                average: (t / (t + 1.)).powi(3),
            }
        });
        let chunk = jobs.len().div_ceil(buffers.len());
        jobs.par_chunks_mut(chunk)
            .zip(buffers.par_iter_mut())
            .try_for_each(|(batch, flow)| {
                for job in batch {
                    job.visit(payoffs, &self.steps, policy, flow, discount, cancel)?;
                }
                Some(())
            })
    }
}

impl Job {
    fn visit(
        &mut self,
        payoffs: &Payoffs,
        steps: &[Step],
        policy: &[f64],
        flow: &mut [Flow],
        discount: Option<Discount>,
        cancel: &AtomicBool,
    ) -> Option<()> {
        let plan = payoffs.plan;
        let n = payoffs.worlds();
        let init = |f: &mut Flow, p: f64| {
            f.own = 1.;
            f.mass = p * SCALE;
        };
        if let Some(groups) = payoffs.groups {
            for (f, &(_, p)) in flow.iter_mut().zip(&groups.worlds) {
                init(f, p);
            }
        } else {
            for (f, w) in flow.iter_mut().zip(plan.scenarios) {
                init(f, w.probability);
            }
        }
        let mut gain = Sum::default();
        for &step in steps {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            match step {
                Step::Edge { node, slot, action } => {
                    let (b, index) = payoffs.branch(node);
                    let hero = b.slot / 4 == self.seat;
                    let (parent, rest) = flow[slot * n..].split_at_mut(n);
                    let child = &mut rest[action * n..][..n];
                    for ((out, src), &local) in child.iter_mut().zip(parent).zip(&index.local) {
                        let p = policy[b.cell + local as usize * b.width + action];
                        out.mass = if hero { src.mass } else { src.mass * p };
                        out.own = if hero { src.own * p } else { src.own };
                    }
                }
                Step::Leaf { base, slot } => {
                    for (w, f) in flow[slot * n..][..n].iter_mut().enumerate() {
                        let raw = payoffs.groups.map_or(w, |g| g.worlds[w].0 as usize);
                        let i = (base + plan.order[raw] as usize) * payoffs.stride + self.seat;
                        let value = if payoffs.prizes.is_empty() {
                            plan.net[i] as f64
                        } else {
                            payoffs.prizes[i]
                        };
                        f.ev = f.mass * value;
                        f.best = f.ev;
                    }
                }
                Step::Back {
                    node,
                    slot,
                    row,
                    cell,
                } => {
                    let (b, index) = payoffs.branch(node);
                    let (parent, rest) = flow[slot * n..].split_at_mut(n);
                    let children = &rest[..n * b.width];
                    // Opponent probabilities are already in each child's mass.
                    if b.slot / 4 != self.seat {
                        for f in &mut *parent {
                            f.ev = 0.;
                            f.best = 0.;
                        }
                        for child in children.chunks_exact(n) {
                            for (out, src) in parent.iter_mut().zip(child) {
                                out.ev += src.ev;
                                out.best += src.best;
                            }
                        }
                        continue;
                    }
                    for i in 0..index.starts.len() {
                        let hand = b.at(index, i);
                        let probs = &policy[hand.cells.clone()];
                        let first = hand.scenarios[0] as usize;
                        let own = parent[first].own;
                        let mut mass = Sum::default();
                        let mut q = [Sum::default(); MAX_SIZES + 3];
                        let mut br = [Sum::default(); MAX_SIZES + 3];
                        for &w in hand.scenarios {
                            let w = w as usize;
                            if discount.is_none() {
                                mass.add(parent[w].mass);
                            }
                            parent[w].ev = 0.;
                            parent[w].best = 0.;
                            for (a, child) in children.chunks_exact(n).enumerate() {
                                q[a].add(child[w].ev);
                                if discount.is_none() {
                                    br[a].add(child[w].best);
                                }
                            }
                        }
                        let q = q.map(|v| v.total);
                        // This seat remembers all earlier visible cards and actions.
                        // Its row stays together at every earlier decision of its own,
                        // so carry the aggregate once, in the first member's slot.
                        let ev = probs.iter().zip(q).map(|(p, v)| p * v).sum::<f64>();
                        parent[first].ev = ev;
                        let cells = &mut self.cells[cell + i * b.width..][..b.width];
                        if let Some(d) = discount {
                            for (a, c) in cells.iter_mut().enumerate() {
                                let keep = if c.regret > 0. { d.positive } else { 0.5 };
                                c.regret = c.regret * keep + (q[a] - ev);
                                c.sum = c.sum * d.average + own * probs[a];
                            }
                        } else {
                            // Maximize only after summing compatible hidden worlds.
                            let mass = mass.total;
                            let br = br.map(|v| v.total);
                            let mut best = 0;
                            for a in 1..b.width {
                                if br[a] > br[best] {
                                    best = a;
                                }
                            }
                            parent[first].best = br[best];
                            self.rows[row + i] = Metric {
                                first: hand.cells.start,
                                own,
                                mass,
                                best,
                            };
                            for (a, c) in cells.iter_mut().enumerate() {
                                c.value = if mass > 0. { q[a] / mass } else { 0. };
                                // Local deviations telescope to BR minus profile EV.
                                gain.add(own * probs[a] * (br[best] - br[a]));
                            }
                        }
                    }
                }
            }
        }
        if discount.is_none() {
            let (mut ev, mut best) = (Sum::default(), Sum::default());
            for f in &flow[..n] {
                ev.add(f.ev);
                best.add(f.best);
            }
            self.value = Seat {
                ev: ev.total / SCALE,
                best_response_ev: best.total / SCALE,
                gain: gain.total / SCALE,
            };
        }
        Some(())
    }
}
