//! Simultaneous training on a fixed board. Each work item is one
//! shared draw for a pair of hand vectors. Only the coordinating
//! thread writes the cumulative profile and it always reduces draws
//! in proposal order. Later streets check down to showdown.

mod update;
use super::{Board, COMBOS, Config, Deck, Plan, Policy, Task, plan::STACK, policy::zeros};
use rayon::prelude::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
pub use update::Algorithm;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub batches: u32,
    pub draws: u64,
    /// Proposals with a compatible pair of positive-weight hands.
    pub supported: u64,
}

pub struct Fit {
    policy: Policy,
    plan: Plan,
    progress: Progress,
}

impl Fit {
    pub fn policy(&self) -> &Policy {
        &self.policy
    }
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
    pub fn progress(&self) -> Progress {
        self.progress
    }
}

struct Lane {
    work: Vec<f64>,
    delta: Vec<f64>,
    // A pair updates disjoint action columns. Record which were
    // visited so old entries in this worker never enter a reduction.
    visited: Vec<usize>,
    supported: bool,
}

impl Lane {
    fn collect(
        &mut self,
        policy: &Policy,
        deck: &Deck<'_>,
        task: Task,
        fixed: Option<&super::Ranks<'_>>,
    ) -> Result<(), &'static str> {
        self.visited.clear();
        self.supported = false;
        let b = &policy.board;
        let (draw, order);
        let ranks = if let Some(r) = fixed {
            r
        } else {
            let Some(d) = deck.draw(task.pair, b.line.seed, task.proposal)? else {
                return Ok(());
            };
            draw = d;
            order = draw.ranks();
            &order
        };
        let [a, c] = task.pair;
        ranks.sweep(&b.line.weights[c], false, |h, _, m| {
            self.supported |= m.total > 0. && b.line.weights[a][h] > 0.;
        });
        if self.supported {
            policy.pass(
                ranks,
                a,
                c,
                &mut self.delta,
                &mut self.work,
                Some(&mut self.visited),
            );
            if task.both {
                policy.pass(
                    ranks,
                    c,
                    a,
                    &mut self.delta,
                    &mut self.work,
                    Some(&mut self.visited),
                );
            }
        }
        Ok(())
    }
}

/// Fit only the specified betting round. The callback runs on the
/// calling thread between batches. No partial policy on cancellation.
pub fn train(
    board: Arc<Board>,
    config: Config,
    stop: &AtomicBool,
    report: impl FnMut(Progress),
) -> Result<Option<Fit>, String> {
    train_at(board, config, 0, stop, report)
}

/// As in [train], with an explicit proposal offset relative to the
/// start of this street. Reusing an offset gives paired draws. Use
/// disjoint blocks, including any evaluations, for independent trials.
pub fn train_at(
    board: Arc<Board>,
    config: Config,
    offset: u64,
    stop: &AtomicBool,
    mut report: impl FnMut(Progress),
) -> Result<Option<Fit>, String> {
    let plan = board.plan_at(config, offset)?;
    let cancelled = || stop.load(Ordering::Relaxed);
    if cancelled() {
        return Ok(None);
    }
    let mut policy = Policy::uniform(board.clone(), plan.reserved_bytes)?;
    let n = policy.data.len();
    let mut average = zeros(n)?;
    let mut regret = zeros(n)?;
    let mut delta = zeros(n)?;
    let deck = board.deck()?;
    let len = board.scratch_len();
    let mut lanes = (0..plan.workers)
        .map(|_| {
            // The lane budget includes one index per tree node.
            let mut visited = Vec::new();
            visited
                .try_reserve_exact(n / COMBOS)
                .map_err(|_| "Could not reserve visited board actions.")?;
            Ok(Lane {
                delta: zeros(n)?,
                visited,
                work: zeros(len)?,
                supported: false,
            })
        })
        .collect::<Result<Vec<_>, &'static str>>()?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(plan.workers)
        .stack_size(STACK)
        .build()
        .map_err(|e| e.to_string())?;
    // No hidden cards are sampled on a river with two dealt seats.
    // Every proposal in a batch gives the same vector, even though
    // the policy changes between batches. Keep the full interval.
    let fixed = if board.exact_river() {
        let t = plan.task(0, 0).unwrap();
        Some(
            deck.draw(t.pair, board.line.seed, t.proposal)?
                .ok_or("Missing the two river ranges.")?,
        )
    } else {
        None
    };
    let order = fixed.as_ref().map(|draw| draw.ranks());
    let repeats = if order.is_some() { plan.per_batch() } else { 1 };
    let tasks = plan.per_batch() / repeats;
    let mut progress = Progress::default();
    let mut seen = [false; crate::table::MAX_SEATS];
    for batch in 0..config.batches {
        delta.fill(0.);
        for first in (0..tasks).step_by(plan.workers) {
            if cancelled() {
                return Ok(None);
            }
            let k = plan.workers.min(tasks - first);
            let wave = &mut lanes[..k];
            pool.install(|| {
                wave.par_iter_mut().enumerate().try_for_each(|(i, lane)| {
                    lane.collect(
                        &policy,
                        &deck,
                        plan.task(batch, first + i).unwrap(),
                        order.as_ref(),
                    )
                })
            })?;
            for (i, lane) in wave.iter().enumerate() {
                progress.draws += repeats as u64;
                if lane.supported {
                    let task = plan.task(batch, first + i).unwrap();
                    seen[task.pair[0]] = true;
                    if task.both {
                        seen[task.pair[1]] = true;
                    }
                    progress.supported += repeats as u64;
                    for &base in &lane.visited {
                        let column = base..base + COMBOS;
                        // Repeated additions match the original order,
                        // including non-power-of-two batch sizes.
                        let dst = &mut delta[column.clone()];
                        let src = &lane.delta[column];
                        for _ in 0..repeats {
                            for (sum, &d) in dst.iter_mut().zip(src) {
                                *sum += d;
                            }
                        }
                    }
                }
            }
        }
        let t = batch + 1;
        let factors = config.rule.factors(t, config.batches)?;
        policy.accumulate(&mut average, factors.keep, factors.add);
        if t < config.batches {
            policy.update(factors, config.draws, &mut regret, &delta);
        }
        progress.batches = t;
        report(progress);
        if cancelled() {
            return Ok(None);
        }
    }
    if plan.actors.iter().any(|&s| !seen[s]) {
        return Err("No compatible draws for a player. Choose a wider line or more draws.".into());
    }
    policy.data = average;
    policy.normalize();
    Ok(Some(Fit {
        policy,
        plan,
        progress,
    }))
}
