//! Keep one expanded turn in memory. The final f64 strategy allocation
//! holds the live f32 policy and regrets until training finishes.
use super::*;
use crate::table::turn::Plan;
use rayon::prelude::*;

// Only the active player changed. Rounding the other side again after
// normalizing on read could perturb a policy between opponent passes.
fn save(plan: &Plan, side: usize, play: &mut [f32], block: &[f64], pool: &ThreadPool) {
    let store = |street: Street, out: &mut [f32], data: &[f64]| {
        for row in plan
            .rows
            .iter()
            .flatten()
            .filter(|r| r.side == side && r.street == street)
        {
            for (p, &v) in out[row.cells.clone()]
                .iter_mut()
                .zip(&data[row.cells.clone()])
            {
                *p = v as f32;
            }
        }
    };
    let (front, rivers) = play.split_at_mut(plan.turn);
    let (begin, tail) = block.split_at(plan.turn);
    store(Street::Turn, front, begin);
    if plan.river == 0 {
        return;
    }
    if tail.len() < 65_536 || pool.current_num_threads() == 1 {
        for (out, data) in rivers
            .chunks_exact_mut(plan.river)
            .zip(tail.chunks_exact(plan.river))
        {
            store(Street::River, out, data);
        }
    } else {
        pool.install(|| {
            rivers
                .par_chunks_exact_mut(plan.river)
                .zip_eq(tail.par_chunks_exact(plan.river))
                .for_each(|(out, data)| store(Street::River, out, data))
        });
    }
}

impl Game {
    pub(super) fn train_small(
        self: &Arc<Self>,
        opts: Options,
        pool: &ThreadPool,
        stop: &AtomicBool,
        mut progress: impl FnMut(Progress),
    ) -> Result<Option<Solution>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.check_options(opts, Precision::Small)?;
        let mut walk = Walk::new(self, pool, stop);
        let mut opening = zeros::<f64>(self.layout.opening)?;
        for row in self.rows.iter().flatten() {
            opening[row.cells.clone()].fill(1. / row.children.len() as f64);
        }
        let largest = self
            .turns
            .branches
            .iter()
            .map(|b| b.data.span.len())
            .max()
            .unwrap();
        let mut scratch = zeros::<f64>(self.layout.opening + largest)?;
        let mut sum = zeros::<f32>(self.layout.cells)?;
        let mut policy = zeros::<f64>(self.layout.cells)?;
        // A zero row expands to uniform. The view borrows the original
        // allocation, with no pointer ownership or alignment changes.
        let (regret, play) =
            bytemuck::cast_slice_mut::<f64, f32>(&mut policy).split_at_mut(self.layout.cells);
        for round in 1..=opts.rounds {
            let rule = Rule::new(opts, round)?;
            for s in 0..2 {
                if !walk.walk(s, &opening, false, |e, b| {
                    let part = b.data.span.clone();
                    let saved = &mut play[part.clone()];
                    let block = &mut scratch[..part.len()];
                    e.plan.average(saved, block, pool);
                    self.send_to(b, &opening, block);
                    if !e.pass(s, block, pool, stop, false) {
                        return false;
                    }
                    Tables {
                        policy: block,
                        regret: &mut regret[part.clone()],
                        sum: &mut sum[part],
                    }
                    .advance(e, rule, s, pool);
                    save(&e.plan, s, saved, block, pool);
                    true
                }) {
                    return Ok(None);
                }
                Tables {
                    policy: &mut opening,
                    regret: &mut *regret,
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
            }
            let last = round == opts.rounds;
            if last || (opts.check_every > 0 && round.is_multiple_of(opts.check_every)) {
                let Some(report) = self.checkpoint(&mut walk, &sum, &mut scratch, pool, stop)
                else {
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
                if last || opts.target.is_some_and(|v| gap <= v) {
                    self.average(&sum, &mut policy, pool);
                    return Ok(Some(Solution {
                        game: self.clone(),
                        policy,
                        report,
                        method: opts.method,
                        rounds: round,
                        precision: Precision::Small,
                    }));
                }
            } else {
                progress(Progress { round, gap: None });
            }
        }
        unreachable!("the last round returns a measured average")
    }
}
