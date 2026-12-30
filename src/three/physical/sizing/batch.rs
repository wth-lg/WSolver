//! Share idle workers between independent solves on the river. Never
//! split a pass or merge learning state between different games.
use super::{Comparison, Menu, Progress};
use crate::three::physical::{check, study::Study};
use rayon::prelude::*;
use std::sync::{Mutex, atomic::AtomicBool};

const STACK: usize = 2 << 20;

#[derive(Clone, Copy, Debug)]
pub enum Activity {
    /// The ordinary solve, which may itself use all the workers.
    Serial(Progress),
    /// Multiple games can be in flight. Count only finished games.
    Parallel {
        completed: usize,
        total: usize,
        limit: usize,
    },
}

#[derive(Debug)]
pub struct Batch {
    pub comparison: Comparison,
    /// Upper limit on the number of concurrent games.
    pub limit: usize,
    /// Conservative upper bound on concurrent solver payloads and
    /// worker stacks. Excludes inputs, summaries and runtime overhead.
    pub peak_bytes: usize,
}

impl Menu {
    /// Re-solve the same games as [Menu::compare]. Use independent workers
    /// only for single-board games with one traversal thread and no clock.
    /// Report the reference first and alternatives in the original order.
    pub fn compare_batch(
        &self,
        study: &Study,
        count: usize,
        cancel: &AtomicBool,
        mut progress: impl FnMut(Activity) + Send,
    ) -> Result<Batch, String> {
        check(cancel)?;
        let mut choices = self.candidates(count)?;
        choices.insert(0, self.sizes().to_vec());
        let total = choices.len();
        let limit = self.concurrency(study, &choices, cancel)?;
        if limit == 1 {
            let comparison =
                self.compare(study, count, cancel, |p| progress(Activity::Serial(p)))?;
            let peak_bytes = std::iter::once(&comparison.reference)
                .chain(&comparison.rows)
                .map(|t| t.peak_bytes)
                .max()
                .unwrap();
            return Ok(Batch {
                comparison,
                limit,
                peak_bytes,
            });
        }
        // Every quote still fits this smaller hard cap, including the
        // evaluator originally selected with the whole memory budget.
        let mut share = study.clone();
        share.memory_mib = study.memory_mib / limit - (STACK >> 20);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(limit)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let update = |completed| Activity::Parallel {
            completed,
            total,
            limit,
        };
        progress(update(0));
        check(cancel)?;
        let mut completed = 0;
        let finish = Mutex::new(|| {
            completed += 1;
            progress(update(completed));
        });
        let results = pool.install(|| {
            choices
                .into_par_iter()
                .map(|sizes| {
                    let t = self.measure(&share, sizes, cancel, |_| {})?;
                    let mut finished = finish.lock().unwrap();
                    check(cancel)?;
                    finished();
                    Ok::<_, String>(t)
                })
                .collect::<Result<Vec<_>, _>>()
        })?;
        check(cancel)?;
        let peak_bytes = limit * (STACK + results.iter().map(|t| t.row.peak_bytes).max().unwrap());
        let mut done = results.into_iter();
        let first = done.next().unwrap();
        let rows = done.map(|r| r.row).collect();
        Ok(Batch {
            comparison: first.finish(self.seat(), rows),
            limit,
            peak_bytes,
        })
    }

    fn concurrency(
        &self,
        study: &Study,
        choices: &[Vec<u32>],
        cancel: &AtomicBool,
    ) -> Result<usize, String> {
        if study.workers <= 1 || study.time_ms.is_some() || self.board().len() != 5 {
            return Ok(1);
        }
        let mut limit = study.workers.min(choices.len());
        for sizes in choices {
            let game = self.restricted(study, sizes)?;
            let plan = game.prepare_auto(cancel)?;
            self.resolve(&plan.layout, sizes.len() == self.sizes().len())?;
            let cost = plan.selection.estimate;
            // Ranking a single board and reporting one-worker training
            // values also stay on the caller. Preserve nested pools for
            // games that already parallelize cards or terminal scans.
            if cost.game.ranks.final_boards != 1 || cost.solve.workers != 1 {
                return Ok(1);
            }
            cost.check(study.memory_mib)?;
            // The measured solve includes a policy and traversal scratch.
            // Pricing uses those same dimensions and adds one decision.
            let bytes = cost.peak_bytes() + plan.layout.cards().price_bytes() + STACK;
            limit = limit.min(study.memory_mib / bytes.div_ceil(1 << 20));
            if limit < 2 {
                return Ok(1);
            }
        }
        Ok(limit)
    }
}
