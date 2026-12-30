//! Re-solve the full game from the start, changing the sizes available to
//! one player at one decision. Never retain a strategy from a previous row.
use super::{Menu, Review};
use crate::{
    table::Action,
    three::physical::{Evaluator, Measurement, Stop, check, study::Study},
};
use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    /// Zero is the reference. The other rows are in candidate order.
    pub index: usize,
    pub total: usize,
    /// None at the start of each new solve.
    pub measurement: Option<Measurement>,
}

#[derive(Debug)]
pub struct Trial {
    pub sizes: Vec<u32>,
    pub kept: Measurement,
    pub last: Measurement,
    pub stop: Stop,
    pub workers: usize,
    pub evaluator: Evaluator,
    /// Maximum of the solve and analysis estimates, excluding the caller,
    /// retained summaries and allocator overhead.
    pub peak_bytes: usize,
    pub elapsed: Duration,
    /// Chance of this betting history given the visible board. Absent
    /// when no joint private deal is compatible with the board.
    pub reach: Option<f64>,
    /// Frequencies in the original action order. Forbidden moves have zero
    /// probability. Absent when the decision was never reached.
    pub rates: Option<Vec<f64>>,
    /// Actor’s net ticks conditional on reaching this exact decision.
    pub conditional: Option<f64>,
}

#[derive(Debug)]
pub struct Comparison {
    pub seat: usize,
    pub actions: Box<[Action]>,
    pub board_chance: f64,
    /// The reference strategy with only this move allowed to change.
    /// Absent on an unplayed reference line.
    pub local: Option<Review>,
    pub reference: Trial,
    pub rows: Vec<Trial>,
}

impl Trial {
    /// Largest permitted gain from changing one player's entire strategy
    /// while the other players stay fixed. Measured in ticks from the start.
    pub fn largest_gain(&self) -> f64 {
        self.kept.values.iter().map(|v| v.gain()).fold(0., f64::max)
    }
}

impl Menu {
    /// All distinct strict subsets of a given size, in bit-mask order.
    /// A count of zero leaves only the legal passive moves.
    pub fn candidates(&self, count: usize) -> Result<Vec<Vec<u32>>, String> {
        if count >= self.sizes().len() {
            return Err(format!("keep fewer than {} sizes", self.sizes().len()));
        }
        Ok((0..1usize << self.sizes().len())
            .filter(|m| m.count_ones() as usize == count)
            .map(|m| {
                self.sizes()
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &x)| (m & (1 << i) != 0).then_some(x))
                    .collect()
            })
            .collect())
    }

    /// Every row starts fresh with the study's own limits, including any
    /// time cap per solve. Values and regret checks refer to each row's
    /// retained strategy in its own restricted game. All seats can adapt
    /// on earlier streets, so the mix of hands reaching here can change.
    pub fn compare(
        &self,
        study: &Study,
        count: usize,
        cancel: &AtomicBool,
        mut progress: impl FnMut(Progress) + Send,
    ) -> Result<Comparison, String> {
        check(cancel)?;
        let subsets = self.candidates(count)?;
        let total = 1 + subsets.len();
        let mut measure = |index, sizes| {
            self.measure(study, sizes, cancel, |measurement| {
                progress(Progress {
                    index,
                    total,
                    measurement,
                })
            })
        };
        let first = measure(0, self.sizes().to_vec())?;
        let mut rows = Vec::with_capacity(subsets.len());
        for (i, sizes) in subsets.into_iter().enumerate() {
            rows.push(measure(i + 1, sizes)?.row);
        }
        Ok(first.finish(self.seat(), rows))
    }

    pub(super) fn restricted(&self, study: &Study, sizes: &[u32]) -> Result<Study, String> {
        let mut game = study.clone();
        if let Some(rule) = self.restriction(sizes)? {
            game.locks.push(rule);
        }
        Ok(game)
    }

    pub(super) fn measure(
        &self,
        study: &Study,
        sizes: Vec<u32>,
        cancel: &AtomicBool,
        mut progress: impl FnMut(Option<Measurement>) + Send,
    ) -> Result<Measured, String> {
        check(cancel)?;
        let start = Instant::now();
        progress(None);
        let game = self.restricted(study, &sizes)?;
        let reference = sizes.len() == self.sizes().len();
        let plan = game.prepare_auto(cancel)?;
        // Only the reference needs the free-decision check. Additional
        // rows carry exactly the same tree plus the validated new lock.
        let node = self.resolve(&plan.layout, reference)?;
        let estimate = plan.selection.estimate.peak_bytes();
        let solved = plan
            .layout
            .solve_auto(plan.options, cancel, |m| progress(Some(m)))?;
        check(cancel)?;
        let profile = &solved.profile;
        let cost = profile.analysis_cost(solved.workers, game.memory_mib)?;
        let a = profile.analyze_with_workers(
            node,
            self.board(),
            solved.workers,
            game.memory_mib,
            cancel,
        )?;
        let d = &a.decision;
        let conditional = d.rates.as_ref().map(|_| {
            d.hands
                .iter()
                .zip(&a.prices)
                .filter_map(|(h, p)| Some(h.share? * p.as_ref()?.policy))
                .sum()
        });
        let local = if reference && d.rates.is_some() {
            Some(a.sizes()?)
        } else {
            None
        };
        let row = Trial {
            sizes,
            kept: solved.kept,
            last: solved.last,
            stop: solved.stop,
            workers: solved.workers,
            evaluator: profile.game().evaluator(),
            peak_bytes: estimate.max(cost.bytes),
            elapsed: start.elapsed(),
            reach: d.reach,
            rates: a.decision.rates,
            conditional,
        };
        check(cancel)?;

        Ok(Measured {
            row,
            local,
            actions: a.actions,
            board_chance: a.decision.board_chance,
        })
    }
}

pub(super) struct Measured {
    pub row: Trial,
    local: Option<Review>,
    actions: Box<[Action]>,
    board_chance: f64,
}

impl Measured {
    pub(super) fn finish(self, seat: usize, rows: Vec<Trial>) -> Comparison {
        Comparison {
            seat,
            actions: self.actions,
            board_chance: self.board_chance,
            local: self.local,
            reference: self.row,
            rows,
        }
    }
}
