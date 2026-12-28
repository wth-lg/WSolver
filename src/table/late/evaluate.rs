//! Fit one response per active seat, then freeze and score on fresh deals.
//! The signed change describes this deviation in this restricted game.
//! Noise, underfitting and overfitting can all produce negative changes.

use super::{Deal, Observation, Profile, plan::*};
pub use crate::table::sampled::evaluate::{Estimate, Options, Seat};
use crate::table::{Action, deals::sample::STREAM_END, heads_up::CLASSES};
use rayon::{ThreadPool, prelude::*};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

pub(super) const BLOCK: usize = 512;
pub(super) const STACK: usize = 512 * 1024;

/// Starting point for this game. The generic sampled defaults fit too few
/// hands in the smaller flop groups to compare responses reliably.
pub const RECOMMENDED: Options = Options {
    fit: 2_097_152,
    test: 262_144,
    threads: 4,
    max_memory_mb: 128,
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// Deals supporting the response given the two opponents' actions.
    pub fit_samples: u32,
    /// Absent for unobserved hands. In that case keep the original mix.
    pub action: Option<Action>,
    slot: u8,
}

pub struct Evaluation {
    pub seed: u64,
    pub training: Range<u64>,
    pub fit: Range<u64>,
    pub test: Range<u64>,
    /// Button, small blind and big blind. Values are net ticks before posts,
    /// four per big blind. Each deviation changes one seat in isolation.
    pub seats: [Seat; 3],
    branches: Vec<Branch>,
    choices: Vec<Choice>,
}

impl Evaluation {
    pub fn choice(&self, node: usize, key: Observation) -> Option<&Choice> {
        let i = self.branches.binary_search_by_key(&node, |b| b.node).ok()?;
        self.choices.get(self.branches[i].index(key)?)
    }
}

impl Profile {
    /// Fit against the immutable average opponents on the first unused
    /// proposals. Evaluate baseline and response on the same second interval.
    /// The intervals replay on repeated calls. Standard errors cover only
    /// scoring uncertainty conditional on training and fitting. For this
    /// tree start with [RECOMMENDED] and check sensitivity to the fit size.
    pub fn evaluate(&self, o: Options, cancel: &AtomicBool) -> Result<Option<Evaluation>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let count = u64::from(o.fit) + u64::from(o.test);
        if o.fit == 0
            || o.test == 0
            || count > 20_000_000
            || !(1..=16).contains(&o.threads)
            || !(1..=256).contains(&o.max_memory_mb)
        {
            return Err("Use positive fit and test counts totaling at most 20000000 deals, 1–16 workers and 1–256 MiB.".into());
        }
        let training = self.proposals();
        if training.end > STREAM_END - count {
            return Err("Evaluation exceeds the remaining proposal stream.".into());
        }
        let bytes = 3 * FLOP_ROWS * size_of::<[f64; NODES]>()
            + self.rows.len() * size_of::<Choice>()
            + o.threads * STACK
            + BLOCK * size_of::<Contributions>()
            + 1024 * 1024;
        if bytes > o.max_memory_mb * 1024 * 1024 {
            return Err(format!(
                "Evaluation needs {} MiB beyond the trained profile.",
                bytes.div_ceil(1024 * 1024)
            ));
        }
        let fit = training.end..training.end + u64::from(o.fit);
        let test = fit.end..fit.end + u64::from(o.test);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let pass = Pass {
            profile: self,
            cancel,
            pool,
        };
        let Some(choices) = pass.fit(fit.clone())? else {
            return Ok(None);
        };
        let Some(seats) = pass.score(test.clone(), &choices)? else {
            return Ok(None);
        };
        Ok(Some(Evaluation {
            seed: self.options().seed,
            training,
            fit,
            test,
            seats,
            choices,
            branches: self.plan.branches.clone(),
        }))
    }
}

pub(super) struct Pass<'a> {
    pub profile: &'a Profile,
    pub pool: ThreadPool,
    pub cancel: &'a AtomicBool,
}

impl Pass<'_> {
    // A bounded block of proposal slots makes the reduction order independent
    // of the number of workers. A cancelled block is always discarded.
    pub fn draw<T: Send + Clone>(
        &self,
        range: Range<u64>,
        empty: T,
        visit: impl Fn(&mut T, Deal) + Sync,
        mut take: impl FnMut(&T),
    ) -> Result<bool, String> {
        let mut slots = vec![empty; BLOCK];
        for start in (range.start..range.end).step_by(BLOCK) {
            let count = (range.end - start).min(BLOCK as u64) as usize;
            let block = &mut slots[..count];
            let status: Result<(), Option<&'static str>> = self.pool.install(|| {
                block
                    .par_iter_mut()
                    .enumerate()
                    .with_min_len(8)
                    .try_for_each(|(i, x)| {
                        if self.cancel.load(Ordering::Relaxed) {
                            return Err(None);
                        }
                        let d = Deal::draw(self.profile.options().seed, start + i as u64)
                            .map_err(Some)?;
                        visit(x, d);
                        Ok(())
                    })
            });
            if let Err(e) = status {
                return e.map_or(Ok(false), |s| Err(s.into()));
            }
            for x in block {
                take(x);
            }
        }
        Ok(!self.cancel.load(Ordering::Relaxed))
    }
}

// For a single deal, each seat can follow any of its own actions. Only the
// other two seats' trained probabilities contribute to its terminal weights.
#[derive(Clone)]
struct Contributions {
    keys: [usize; 3],
    flow: [[f64; 3]; NODES],
}

impl Profile {
    fn contributions(&self, c: &mut Contributions, d: Deal) {
        c.keys = keys(&d);
        c.flow[0] = [1.; 3];
        for b in &self.plan.branches {
            let reach = c.flow[b.node];
            for (a, &p) in self.rows[b.row(&c.keys)].strategy().iter().enumerate() {
                let mut next = reach.map(|r| r * p);
                next[b.actor] = reach[b.actor];
                c.flow[b.first + a] = next;
            }
        }
        for &(leaf, net) in self.plan.leaves(&d) {
            for (r, w) in c.flow[leaf].iter_mut().zip(net) {
                *r *= w;
            }
        }
    }
}

impl Pass<'_> {
    fn fit(&self, range: Range<u64>) -> Result<Option<Vec<Choice>>, String> {
        let p = self.profile;
        let mut choices = vec![Choice::default(); p.rows.len()];
        let mut worlds = vec![[0.; NODES]; 3 * FLOP_ROWS];
        let empty = Contributions {
            keys: [0; 3],
            flow: [[0.; 3]; NODES],
        };
        let leaves: Vec<_> = (0..NODES)
            .filter(|&i| p.tree().node(i).unwrap().actor().is_none())
            .collect();
        if !self.draw(
            range,
            empty,
            |c, d| p.contributions(c, d),
            |c| {
                for b in &p.plan.branches {
                    if c.flow[b.node][b.actor] > 0. {
                        choices[b.row(&c.keys)].fit_samples += 1;
                    }
                }
                for hero in 0..3 {
                    let sum = &mut worlds[hero * FLOP_ROWS + c.keys[hero]];
                    for &leaf in &leaves {
                        sum[leaf] += c.flow[leaf][hero];
                    }
                }
            },
        )? {
            return Ok(None);
        }
        for hero in 0..3 {
            for class in 0..CLASSES {
                if self.cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                let mut pre = [0.; NODES];
                for feature in 0..FEATURES {
                    let row = class + feature * CLASSES;
                    let v = &mut worlds[hero * FLOP_ROWS + row];
                    p.select(hero, row, true, v, &mut choices);
                    // Hide the board again before choosing any preflop action.
                    for (sum, &cost) in pre.iter_mut().zip(v.iter()) {
                        *sum += cost;
                    }
                }
                p.select(hero, class, false, &mut pre, &mut choices);
            }
        }
        Ok(Some(choices))
    }
}

impl Profile {
    fn select(
        &self,
        hero: usize,
        row: usize,
        flop: bool,
        v: &mut [f64; NODES],
        choices: &mut [Choice],
    ) {
        for b in self.plan.branches.iter().rev().filter(|b| b.flop == flop) {
            let children = &v[b.first..b.first + b.len];
            v[b.node] = if b.actor == hero {
                let choice = &mut choices[b.start + row];
                if choice.fit_samples == 0 {
                    // No compatible deal contributes any utility here.
                    0.
                } else {
                    let mut best = 0;
                    for a in 1..b.len {
                        if children[a] > children[best] {
                            best = a;
                        }
                    }
                    choice.slot = best as u8;
                    choice.action = self
                        .tree()
                        .node(b.node)
                        .unwrap()
                        .choices()
                        .nth(best)
                        .map(|x| x.0);
                    children[best]
                }
            } else {
                // Opponent action probabilities are already in the leaves.
                children.iter().sum()
            };
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Moment {
    mean: f64,
    m2: f64,
}

impl Moment {
    fn add(&mut self, x: f64, n: f64) {
        let d = x - self.mean;
        self.mean += d / n;
        self.m2 += d * (x - self.mean);
    }
    fn estimate(self, n: f64) -> Estimate {
        Estimate {
            ticks: self.mean,
            standard_error: (n > 1.).then(|| (self.m2 / (n * (n - 1.))).sqrt()),
        }
    }
}

impl Pass<'_> {
    fn score(&self, range: Range<u64>, choices: &[Choice]) -> Result<Option<[Seat; 3]>, String> {
        let p = self.profile;
        let mut moments = [[Moment::default(); 3]; 3];
        let mut n = 0.;
        if !self.draw(
            range,
            [[0.; 2]; 3],
            |out, d| {
                let keys = keys(&d);
                let mut values = [[[0.; 2]; 3]; NODES];
                for &(i, v) in p.plan.leaves(&d) {
                    values[i] = v.map(|z| [z, z]);
                }
                for b in p.plan.branches.iter().rev() {
                    let id = b.row(&keys);
                    let mut sum = [[0.; 2]; 3];
                    for (a, &prob) in p.rows[id].strategy().iter().enumerate() {
                        for (seat, pay) in sum.iter_mut().zip(values[b.first + a]) {
                            seat[0] += prob * pay[0];
                            seat[1] += prob * pay[1];
                        }
                    }
                    // Change only the acting player's own response channel.
                    if choices[id].action.is_some() {
                        sum[b.actor][1] = values[b.first + choices[id].slot as usize][b.actor][1];
                    }
                    values[b.node] = sum;
                }
                *out = values[0];
            },
            |out| {
                n += 1.;
                for (mom, &[a, b]) in moments.iter_mut().zip(out) {
                    mom[0].add(a, n);
                    mom[1].add(b, n);
                    mom[2].add(b - a, n);
                }
            },
        )? {
            return Ok(None);
        }
        Ok(Some(moments.map(|[a, b, c]| Seat {
            baseline: a.estimate(n),
            deviation: b.estimate(n),
            change: c.estimate(n),
        })))
    }
}
