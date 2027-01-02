use super::{AtomicBool, Ordering, Plan, ThreadPool, plan::Choice};
use rayon::prelude::*;
use std::sync::Arc;

/// Net ticks from the turn, including the initial pot as a prize. Per-hand
/// arrays follow the private pairs in [super::Chance::hands].
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    pub played: f64,
    pub best: f64,
    pub by_hand: Vec<f64>,
    pub reply: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Evaluation {
    pub seats: [Values; 2],
}

impl Evaluation {
    /// Half the sum of unilateral improvements, in ticks, for this
    /// conditional two-player game and its chosen sizes only.
    pub fn gap(&self) -> f64 {
        self.seats
            .iter()
            .map(|s| (s.best - s.played).max(0.))
            .sum::<f64>()
            * 0.5
    }
}

pub(super) struct Work {
    pub reach: [Vec<f64>; 2],
    pub values: Vec<f64>,
    pub best: Vec<f64>,
    batch: Vec<[f64; 8]>,
}

impl Work {
    pub fn card(&mut self, p: &Plan, i: usize, s: usize, policy: &[f64], best: bool) {
        let start = p.turn + i * p.river;
        let on_card = &policy[start..start + p.river];
        p.forward(policy, on_card, self);
        self.values.fill(0.);
        p.prices(
            &p.cards.rivers[i],
            s,
            &self.reach[1 - s],
            &mut self.values,
            &mut self.batch,
        );
        if best {
            self.best.copy_from_slice(&self.values);
        }
        p.backward(s, true, on_card, self, best);
    }

    pub(super) fn reshape(&mut self, n: usize, h: [usize; 2]) {
        for (v, width) in self.reach.iter_mut().zip(h) {
            v.resize(n * width, 0.);
        }
        let len = n * h[0].max(h[1]);
        self.values.resize(len, 0.);
        self.best.resize(len, 0.);
    }

    pub fn new(n: usize, h: [usize; 2], river: bool) -> Self {
        let m = h[0].max(h[1]);
        Self {
            reach: h.map(|k| vec![0.; n * k]),
            values: vec![0.; n * m],
            best: vec![0.; n * m],
            batch: Vec::with_capacity(if river { 3 * m } else { 0 }),
        }
    }
}

pub(super) fn buffers(nodes: usize, [x, y]: [usize; 2], cached: bool) -> usize {
    let m = x.max(y);
    let all = nodes * (x + y + 2 * m);
    let cells = if cached {
        all
    } else {
        all + (all + 24 * m) * super::RIVERS
    };
    cells * size_of::<f64>()
}

impl Plan {
    /// Numeric payload of all traversal buffers, separate from the
    /// precomputed deal matrix, supplied policies and returned reports.
    pub fn sweep_bytes(&self) -> usize {
        buffers(
            self.tree.node_count(),
            self.cards.chance.hands().map(<[_]>::len),
            self.cache.is_some(),
        )
    }

    /// Initial public behavior, equally likely actions at every decision.
    pub fn uniform(&self) -> Vec<f64> {
        let mut v = vec![0.; self.cells()];
        self.fill_uniform(&mut v);
        v
    }
    pub(super) fn fill_uniform(&self, v: &mut [f64]) {
        for (i, row) in self.rows.iter().enumerate() {
            let Some(r) = row else { continue };
            let p = 1. / r.children.len() as f64;
            if r.river() {
                for c in self.cards.cards() {
                    v[self.actions(i, Some(c)).unwrap()].fill(p);
                }
            } else {
                v[r.cells.clone()].fill(p);
            }
        }
    }

    pub(super) fn validate(&self, policy: &[f64]) -> Result<(), &'static str> {
        if policy.len() != self.cells() || policy.iter().any(|p| !(0.0..=1.).contains(p)) {
            return Err("Use a probability for every strategy cell.");
        }
        for r in self.rows.iter().flatten() {
            let width = self.cards.chance.hands[r.side].len();
            for k in 0..if r.river() {
                self.cards.rivers.len()
            } else {
                1
            } {
                let start = r.cells.start
                    + if r.river() {
                        self.turn + k * self.river
                    } else {
                        0
                    };
                for h in 0..width {
                    let sum = (0..r.children.len())
                        .map(|a| policy[start + a * width + h])
                        .sum::<f64>();
                    if (sum - 1.).abs() > 1e-10 {
                        return Err("Action probabilities must sum to one for each hand.");
                    }
                }
            }
        }
        Ok(())
    }

    fn forward(&self, policy: &[f64], on_card: &[f64], work: &mut Work) {
        let widths = self.cards.chance.hands().map(<[_]>::len);
        for (v, n) in work.reach.iter_mut().zip(widths) {
            v[..n].fill(1.);
        }
        for (node, row) in self.rows.iter().enumerate() {
            let Some(r) = row else { continue };
            let strategy = if r.river() { on_card } else { policy };
            let probs = &strategy[r.cells.clone()];
            for (side, (v, n)) in work.reach.iter_mut().zip(widths).enumerate() {
                let (prefix, tail) = v.split_at_mut(r.children.start * n);
                let parent = &prefix[node * n..(node + 1) * n];
                for (a, child) in tail.chunks_exact_mut(n).take(r.children.len()).enumerate() {
                    if side == r.side {
                        let p = &probs[a * n..(a + 1) * n];
                        for i in 0..n {
                            child[i] = parent[i] * p[i];
                        }
                    } else {
                        child.copy_from_slice(parent);
                    }
                }
            }
        }
    }

    fn backward(&self, side: usize, river: bool, policy: &[f64], work: &mut Work, best: bool) {
        let width = self.cards.chance.hands[side].len();
        for (i, row) in self.rows.iter().enumerate().rev() {
            let Some(r) = row else { continue };
            if r.river() != river {
                continue;
            }
            let own = side == r.side;
            let probs = own.then(|| &policy[r.cells.clone()]);
            reduce(i, width, r, &mut work.values, probs, false);
            if best {
                reduce(i, width, r, &mut work.best, probs, true);
            }
        }
    }
}

pub(super) fn reduce(
    index: usize,
    n: usize,
    r: &Choice,
    values: &mut [f64],
    policy: Option<&[f64]>,
    best: bool,
) {
    let (prefix, suffix) = values.split_at_mut(r.children.start * n);
    let out = &mut prefix[index * n..(index + 1) * n];
    out.fill(if best && policy.is_some() {
        f64::NEG_INFINITY
    } else {
        0.
    });
    for (a, child) in suffix.chunks_exact(n).take(r.children.len()).enumerate() {
        if let Some(p) = policy {
            if best {
                for (v, &q) in out.iter_mut().zip(child) {
                    *v = v.max(q);
                }
            } else {
                let col = &p[a * n..(a + 1) * n];
                for j in 0..n {
                    out[j] += col[j] * child[j];
                }
            }
        } else {
            for j in 0..n {
                out[j] += child[j];
            }
        }
    }
}

/// Reusable traversal workspace. A best response can adapt to public cards
/// and observed actions. It cannot adapt to another player's hidden hand.
pub struct Engine {
    pub(super) plan: Arc<Plan>,
    pub(super) turn: Work,
    pub(super) rivers: Vec<Work>,
}

impl Engine {
    pub fn new(plan: Arc<Plan>, limit: usize) -> Result<Self, &'static str> {
        if plan.sweep_bytes() > limit {
            return Err("Increase the traversal budget or choose fewer bet sizes.");
        }
        let n = plan.tree.node_count();
        let h = plan.cards.chance.hands().map(<[_]>::len);
        let turn = Work::new(n, h, false);
        let rivers = if plan.cache.is_some() {
            Vec::new()
        } else {
            plan.cards.cards().map(|_| Work::new(n, h, true)).collect()
        };
        Ok(Self { plan, turn, rivers })
    }

    pub fn plan(&self) -> &Arc<Plan> {
        &self.plan
    }

    pub(super) fn pass(
        &mut self,
        s: usize,
        policy: &[f64],
        pool: &ThreadPool,
        stop: &AtomicBool,
        best: bool,
    ) -> bool {
        let p = &self.plan;
        if let Some(cache) = &p.cache {
            if stop.load(Ordering::Relaxed) {
                return false;
            }
            p.forward(policy, &[], &mut self.turn);
            cache.prices(p, s, &mut self.turn, pool);
            if best {
                self.turn.best.copy_from_slice(&self.turn.values);
            }
            p.backward(s, false, policy, &mut self.turn, best);
            return !stop.load(Ordering::Relaxed);
        }
        let done = pool.install(|| {
            self.rivers.par_iter_mut().enumerate().all(|(i, w)| {
                if stop.load(Ordering::Relaxed) {
                    return false;
                }
                w.card(p, i, s, policy, best);
                true
            })
        });
        if !done || stop.load(Ordering::Relaxed) {
            return false;
        }

        // Only the first node on each river path and the forced terminals
        // cross this boundary. Sum before taking any turn maximum.
        let t = &mut self.turn;
        let n = p.cards.chance.hands[s].len();
        let first = &self.rivers[0];
        for (i, row) in p.rows.iter().enumerate() {
            if let Some(r) = row
                && !r.river()
            {
                for h in 0..2 {
                    let size = p.cards.chance.hands[h].len();
                    let ids = i * size..(i + 1) * size;
                    t.reach[h][ids.clone()].copy_from_slice(&first.reach[h][ids]);
                }
            }
        }
        for &i in &p.exits {
            let at = i * n..(i + 1) * n;
            t.values[at.clone()].fill(0.);
            if best {
                t.best[at].fill(0.);
            }
        }
        for w in &self.rivers {
            for &i in &p.exits {
                let at = i * n..(i + 1) * n;
                for (a, &b) in t.values[at.clone()].iter_mut().zip(&w.values[at.clone()]) {
                    *a += b;
                }
                if best {
                    for (a, &b) in t.best[at.clone()].iter_mut().zip(&w.best[at]) {
                        *a += b;
                    }
                }
            }
        }
        p.backward(s, false, policy, t, best);
        true
    }

    /// Evaluate the supplied behavior profile. Run both best responses
    /// against the same fixed opponent policy, including off-path actions.
    pub fn evaluate(
        &mut self,
        policy: &[f64],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Evaluation>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.plan.validate(policy)?;
        let mut seat = |s: usize| {
            if !self.pass(s, policy, pool, stop, true) {
                return None;
            }
            let h = &self.plan.cards.chance.hands[s];
            let mean = |v: &[f64]| {
                h.iter()
                    .zip(v)
                    .map(|(hand, x)| hand.probability * x)
                    .sum::<f64>()
            };
            let by_hand = self.turn.values[..h.len()].to_vec();
            let reply = self.turn.best[..h.len()].to_vec();
            Some(Values {
                played: mean(&by_hand),
                best: mean(&reply),
                by_hand,
                reply,
            })
        };
        let Some(a) = seat(0) else { return Ok(None) };
        let Some(b) = seat(1) else { return Ok(None) };
        Ok(Some(Evaluation { seats: [a, b] }))
    }
}
