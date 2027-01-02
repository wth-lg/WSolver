use super::{AtomicBool, Game, Ordering, ThreadPool, evaluate::Walk};
use crate::{
    postflop::update::Method,
    table::{
        streets::Street,
        turn::{
            Evaluation, Options, Progress,
            train::{Rule, Tables, normalize},
        },
    },
};
use std::sync::Arc;

pub struct Solution {
    pub(super) game: Arc<Game>,
    pub(super) policy: Vec<f64>,
    pub(super) report: Evaluation,
    method: Method,
    rounds: u32,
}

impl Solution {
    pub fn game(&self) -> &Arc<Game> {
        &self.game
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

fn zeros(n: usize) -> Result<Vec<f64>, &'static str> {
    let mut out = Vec::new();
    out.try_reserve_exact(n)
        .map_err(|_| "Cannot reserve the flop training arrays.")?;
    out.resize(n, 0.);
    Ok(out)
}

impl Game {
    fn opening_average(&self, sum: &[f64], dst: &mut [f64]) {
        let first = self.layout.opening;
        dst[..first].copy_from_slice(&sum[..first]);
        for r in self.rows.iter().flatten() {
            normalize(&mut dst[r.cells.clone()], self.layout.hands[r.side]);
        }
    }

    fn average(&self, sum: &[f64], dst: &mut [f64]) {
        self.opening_average(sum, dst);
        for t in &self.turns.branches {
            let part = t.data.span.clone();
            t.data.plan.average(&sum[part.clone()], &mut dst[part]);
        }
        self.send_opening(dst);
    }

    // A checkpoint needs only the shared flop and one turn's average.
    // Leave the live strategy and the two cumulative tables untouched.
    fn checkpoint(
        &self,
        walk: &mut Walk<'_>,
        sum: &[f64],
        scratch: &mut [f64],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Option<Evaluation> {
        let (opening, later) = scratch.split_at_mut(self.layout.opening);
        self.opening_average(sum, opening);
        walk.measure_with(|w, s| {
            w.walk(s, opening, true, |e, b| {
                let span = b.data.span.clone();
                let block = &mut later[..span.len()];
                b.data.plan.average(&sum[span], block);
                self.send_to(b, opening, block);
                e.pass(s, block, pool, stop, true)
            })
        })
    }

    /// Alternate full passes. Update turn and river rows after their own
    /// branch, but wait until every turn has contributed before updating
    /// the shared flop strategy. Measure only the reach-weighted average.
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
        if opts.rounds == 0 || opts.target.is_some_and(|v| !v.is_finite() || v < 0.) {
            return Err("Use a positive round count and a finite nonnegative target.");
        }
        if self.layout.bytes() > opts.bytes {
            return Err("This flop exceeds the training memory budget.");
        }
        let mut walk = Walk::new(self, pool, stop);
        let mut current = self.uniform()?;
        let mut regret = zeros(self.layout.cells)?;
        let mut sum = zeros(self.layout.cells)?;
        let mut scratch = if opts.check_every > 0 && opts.check_every < opts.rounds {
            let largest = self
                .turns
                .branches
                .iter()
                .map(|b| b.data.span.len())
                .max()
                .unwrap();
            zeros(self.layout.opening + largest)?
        } else {
            Vec::new()
        };
        for round in 1..=opts.rounds {
            let rule = Rule::new(opts, round)?;
            for s in 0..2 {
                if !walk.pass(s, &mut current, false, |e, part, policy| {
                    Tables {
                        policy,
                        regret: &mut regret[part.clone()],
                        sum: &mut sum[part],
                    }
                    .advance(e, rule, s, pool)
                }) {
                    return Ok(None);
                }
                Tables {
                    policy: &mut current,
                    regret: &mut regret,
                    sum: &mut sum,
                }
                .step(
                    &self.rows,
                    self.layout.hands[s],
                    rule,
                    s,
                    Street::Flop,
                    &walk.opening,
                );
                self.send_opening(&mut current);
            }
            if round == opts.rounds
                || (opts.check_every > 0 && round.is_multiple_of(opts.check_every))
            {
                let result = if round == opts.rounds {
                    self.average(&sum, &mut current);
                    walk.measure(&mut current)
                } else {
                    self.checkpoint(&mut walk, &sum, &mut scratch, pool, stop)
                };
                let Some(report) = result else {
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
                if round == opts.rounds || opts.target.is_some_and(|v| gap <= v) {
                    if round != opts.rounds {
                        self.average(&sum, &mut current);
                    }
                    return Ok(Some(Solution {
                        game: self.clone(),
                        policy: current,
                        report,
                        method: opts.method,
                        rounds: round,
                    }));
                }
            } else {
                progress(Progress { round, gap: None });
            }
        }
        unreachable!("the last round returns a measured average")
    }
}
