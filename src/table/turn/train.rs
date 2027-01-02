use super::plan::Choice;
use super::{AtomicBool, Engine, Evaluation, Ordering, Plan, ThreadPool, sweep::Work};
use crate::postflop::update::{Method, Prediction, Regret};
use crate::table::streets::Street;
use rayon::prelude::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub method: Method,
    /// Fixed planned horizon, even when a gap target stops training early.
    pub rounds: u32,
    /// Zero for a single final measurement.
    pub check_every: u32,
    /// Maximum half-sum of best response gains, in ticks.
    pub target: Option<f64>,
    /// Combined budget for the matrix, traversal and strategy payloads.
    pub bytes: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub round: u32,
    /// Only present after measuring this round's average strategy.
    pub gap: Option<f64>,
}

pub struct Solution {
    pub(super) plan: Arc<Plan>,
    pub(super) policy: Vec<f64>,
    pub(super) report: Evaluation,
    method: Method,
    rounds: u32,
}

impl Solution {
    pub fn plan(&self) -> &Arc<Plan> {
        &self.plan
    }
    pub fn strategy(&self) -> &[f64] {
        &self.policy
    }
    pub fn evaluation(&self) -> &Evaluation {
        &self.report
    }
    pub fn method(&self) -> Method {
        self.method
    }
    pub fn rounds(&self) -> u32 {
        self.rounds
    }
}

#[derive(Clone, Copy)]
pub(super) struct Rule {
    regret: Regret<f64>,
    average: f64,
    predict: Option<Prediction<f64>>,
}

impl Rule {
    pub(super) fn new(o: Options, round: u32) -> Result<Self, &'static str> {
        match o.method {
            Method::Standard(s) => {
                let (regret, average) = s.coefficients(round, o.rounds)?;
                Ok(Self {
                    regret,
                    average,
                    predict: None,
                })
            }
            Method::Predictive(s) => {
                let w = s.weights(round);
                Ok(Self {
                    regret: Regret::Clipped(w.observed),
                    average: w.average,
                    predict: Some(w),
                })
            }
        }
    }
}

/// Arithmetic stays in f64. Only the two tables that carry history
/// between rounds may round a value on write.
pub(super) trait History: Copy + Default + Send + Sync + Into<f64> {
    const COMPACT: bool;
    fn store(x: f64) -> Self;
    fn expand(src: &[Self], dst: &mut [f64]) {
        for (&s, d) in src.iter().zip(dst) {
            *d = s.into();
        }
    }
}
impl History for f64 {
    const COMPACT: bool = false;
    fn store(x: f64) -> Self {
        x
    }
    fn expand(src: &[Self], dst: &mut [f64]) {
        dst.copy_from_slice(src)
    }
}
impl History for f32 {
    const COMPACT: bool = true;
    fn store(x: f64) -> Self {
        x as f32
    }
}
pub(super) struct Tables<'a, H = f64> {
    pub policy: &'a mut [f64],
    pub regret: &'a mut [H],
    pub sum: &'a mut [H],
}

pub(super) fn normalize(v: &mut [f64], n: usize) {
    let m = v.len() / n;
    // A check versus one bet or a fold versus a call.
    if m == 2 {
        let (a, b) = v.split_at_mut(n);
        for (left, right) in a.iter_mut().zip(b) {
            let total = *left + *right;
            if total > 0. {
                *left /= total;
                *right /= total;
            } else {
                *left = 0.5;
                *right = 0.5;
            }
        }
        return;
    }

    for j in 0..n {
        let total = (0..m).map(|a| v[a * n + j]).sum::<f64>();
        for a in 0..m {
            let p = &mut v[a * n + j];
            *p = if total > 0. {
                *p / total
            } else {
                1. / m as f64
            };
        }
    }
}

impl<H: History> Tables<'_, H> {
    pub(super) fn step(
        self,
        rows: &[Option<Choice>],
        n: usize,
        rule: Rule,
        side: usize,
        street: Street,
        w: &Work,
    ) {
        for (node, row) in rows.iter().enumerate() {
            let Some(r) = row else { continue };
            if r.street != street || r.side != side {
                continue;
            }
            let own = &w.reach[side][node * n..(node + 1) * n];
            let value = &w.values[node * n..(node + 1) * n];
            let actions = &w.values[r.children.start * n..r.children.end * n];
            let policy = &mut self.policy[r.cells.clone()];
            let regret = &mut self.regret[r.cells.clone()];
            let sum = &mut self.sum[r.cells.clone()];
            for a in 0..r.children.len() {
                for h in 0..n {
                    let i = a * n + h;
                    // Average the behavior that was actually played. The
                    // prediction can overwrite the policy once that is done.
                    sum[i] = H::store(rule.average * sum[i].into() + own[h] * policy[i]);
                    let delta = actions[i] - value[h];
                    let old: f64 = regret[i].into();
                    let next = match rule.regret {
                        Regret::Clipped(k) => (k * old + delta).max(0.),
                        Regret::Signed { positive, negative } => {
                            let k = if old > 0. { positive } else { negative };
                            k * old + delta
                        }
                    };
                    regret[i] = H::store(next);
                    policy[i] = match rule.predict {
                        Some(f) => (f.next * next + f.lambda * delta).max(0.),
                        None => next.max(0.),
                    };
                }
            }
            normalize(policy, n);
        }
    }

    pub(super) fn advance(self, e: &Engine, rule: Rule, s: usize, pool: &ThreadPool) {
        let p = &e.plan;
        let n = p.cards.chance.hands[s].len();
        let (pt, pr) = self.policy.split_at_mut(p.turn);
        let (rt, rr) = self.regret.split_at_mut(p.turn);
        let (st, sr) = self.sum.split_at_mut(p.turn);
        Tables {
            policy: pt,
            regret: rt,
            sum: st,
        }
        .step(&p.rows, n, rule, s, Street::Turn, &e.turn);
        if p.river == 0 {
            return;
        }
        pool.install(|| {
            pr.par_chunks_mut(p.river)
                .zip(rr.par_chunks_mut(p.river))
                .zip(sr.par_chunks_mut(p.river))
                .zip(&e.rivers)
                .for_each(|(((policy, regret), sum), w)| {
                    Tables {
                        policy,
                        regret,
                        sum,
                    }
                    .step(&p.rows, n, rule, s, Street::River, w);
                });
        });
    }
}

impl Plan {
    /// Matrix, optional checkdown cache, scratch and four strategy arrays. Excludes small metadata,
    /// hand lists, the folded-card tables and the worker pool itself.
    pub fn training_bytes(&self) -> usize {
        self.cost().bytes()
    }

    // Each visible river is an independent block. Expand the stored
    // probabilities and normalize them while the block is still hot.
    pub(super) fn average<H: History>(&self, src: &[H], dst: &mut [f64], pool: &ThreadPool) {
        let hands = self.cards.chance.hands().map(<[_]>::len);
        let (from, tail) = src.split_at(self.turn);
        let (front, rivers) = dst.split_at_mut(self.turn);
        H::expand(from, front);
        for r in self.rows.iter().flatten().filter(|r| !r.river()) {
            normalize(&mut front[r.cells.clone()], hands[r.side]);
        }
        if self.river == 0 {
            return;
        }
        let expand = |(out, values): (&mut [f64], &[H])| {
            H::expand(values, out);
            for r in self.rows.iter().flatten().filter(|r| r.river()) {
                normalize(&mut out[r.cells.clone()], hands[r.side]);
            }
        };
        if tail.len() < 65_536 || pool.current_num_threads() == 1 {
            rivers
                .chunks_exact_mut(self.river)
                .zip(tail.chunks_exact(self.river))
                .for_each(expand);
        } else {
            pool.install(|| {
                rivers
                    .par_chunks_exact_mut(self.river)
                    .zip_eq(tail.par_chunks_exact(self.river))
                    .for_each(expand)
            });
        }
    }

    /// Alternate full-tree passes. Every turn information set updates once
    /// after integrating all rivers. The second player sees the first
    /// player's new behavior. Cancellation discards the in-progress run.
    pub fn train(
        self: &Arc<Self>,
        opts: Options,
        pool: &ThreadPool,
        stop: &AtomicBool,
        mut progress: impl FnMut(Progress),
    ) -> Result<Option<Solution>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if opts.rounds == 0 || opts.target.is_some_and(|x| !x.is_finite() || x < 0.) {
            return Err("Use a positive round count and a finite nonnegative target.");
        }
        if self.training_bytes() > opts.bytes {
            return Err("This game exceeds the training memory budget.");
        }
        let mut e = Engine::new(Arc::clone(self), self.sweep_bytes())?;
        let mut policy = self.uniform();
        let mut regret = vec![0_f64; self.cells()];
        let mut sum = vec![0.; self.cells()];
        let mut average = vec![0.; self.cells()];
        for round in 1..=opts.rounds {
            let rule = Rule::new(opts, round)?;
            for s in 0..2 {
                if !e.pass(s, &policy, pool, stop, false) {
                    return Ok(None);
                }
                Tables {
                    policy: &mut policy,
                    regret: &mut regret,
                    sum: &mut sum,
                }
                .advance(&e, rule, s, pool);
            }
            if round == opts.rounds
                || (opts.check_every > 0 && round.is_multiple_of(opts.check_every))
            {
                self.average(&sum, &mut average, pool);
                let Some(report) = e.evaluate(&average, pool, stop)? else {
                    return Ok(None);
                };
                let gap = report.gap();
                progress(Progress {
                    round,
                    gap: Some(gap),
                });
                if stop.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                if round == opts.rounds || opts.target.is_some_and(|target| gap <= target) {
                    return Ok(Some(Solution {
                        plan: Arc::clone(self),
                        policy: average,
                        report,
                        method: opts.method,
                        rounds: round,
                    }));
                }
            } else {
                progress(Progress { round, gap: None });
            }
        }
        unreachable!("final round always returns")
    }
}
