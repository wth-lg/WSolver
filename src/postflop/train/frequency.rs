//! A range-wide equality at the first decision, where the deal mass is fixed.
use super::{Layout, Method, Outcome, Preflight, Progress, ReportedOutcome, Trainer, Trial, walk};
use crate::postflop::frequency::{Mirror, Opening, Update};
use std::sync::atomic::AtomicBool;

/// A one-shot chip solve. EVs are chip prices without incentives. Only
/// deviations that respect this frequency contribute to the reported gap.
#[derive(Debug)]
pub struct FrequencyReport<R = ReportedOutcome> {
    /// A full street report from [Trainer::run_frequency], or the measured
    /// root alone from [Trial::run_frequency].
    pub report: R,
    /// Index in the starting decision's actions.
    pub column: usize,
    /// Learning rule used only at the opening.
    pub update: Update,
    /// Requested and measured frequencies are fractions in [0, 1].
    pub target: f64,
    pub achieved: f64,
}

pub(super) enum Constraint {
    Regret(Box<Projection>),
    Mirror(Box<Mirror>),
}

impl Constraint {
    pub fn opening(&self) -> &Opening {
        match self {
            Self::Regret(p) => &p.rule,
            Self::Mirror(m) => m.opening(),
        }
    }

    pub fn policy(
        &mut self,
        pass: walk::Pass,
        width: usize,
        source: &[f32],
        out: &mut [f32],
    ) -> Result<(), &'static str> {
        match (self, pass) {
            (t, walk::Pass::Best | walk::Pass::Profile) => {
                // The same averaged profile is used for reports and both responses.
                super::update::policy(width, source, out);
                t.opening().project(out)?;
            }
            (Self::Regret(t), _) => {
                super::update::policy(width, source, out);
                t.raw.copy_from_slice(out);
                t.rule.project(out)?;
            }
            (Self::Mirror(t), _) => out.copy_from_slice(t.policy()),
        }
        Ok(())
    }
    pub fn best_response(&mut self, values: &[f32], out: &mut [f32]) -> Result<f64, &'static str> {
        match self {
            Self::Regret(p) => p.rule.best_response(values, out),
            Self::Mirror(m) => m.best_response(values, out),
        }
    }
}

pub(super) struct Projection {
    rule: Opening,
    pub raw: Box<[f32]>,
}

fn chance(layout: &Layout) -> usize {
    let width = layout.ranges().into_iter().map(<[_]>::len).max().unwrap();
    let threads = layout.tree().spot().threads;
    // Reserve both lanes, including in a run that measures them separately.
    2 * walk::chance_rows(layout.board().len(), threads) * width
}

fn additional(layout: &Layout, update: Update) -> usize {
    let n = layout.ranges()[0].len();
    let learner = match update {
        Update::Regret => {
            let cells = n * layout.tree().decisions()[0].choices.len();
            Opening::bytes(layout) + size_of::<Box<[f32]>>() + cells * size_of::<f32>()
        }
        Update::Mirror => Mirror::bytes(layout),
    };
    learner + (n + chance(layout)) * size_of::<f64>()
}

impl Preflight {
    /// Memory for [Trainer::run_frequency] including strategy reports,
    /// projection, constrained response and wider sums at chance nodes.
    pub fn frequency_bytes(&self, method: impl Into<Method>) -> Result<usize, &'static str> {
        self.frequency_bytes_with(method, Update::Regret)
    }
    /// Memory for [Trainer::run_frequency_with] under the chosen root update.
    pub fn frequency_bytes_with(
        &self,
        method: impl Into<Method>,
        update: Update,
    ) -> Result<usize, &'static str> {
        if !self.layout.tree().spot().locks.is_empty() {
            return Err("start from a study without hand locks");
        }
        Ok(self
            .estimate(method)?
            .with_reports_bytes
            .saturating_add(additional(&self.layout, update)))
    }
}

impl Trainer {
    /// Solve an unraked heads-up spot with one fixed opening frequency,
    /// using an exact action key and a fraction in [0, 1]. This constrains
    /// the deal-weighted range, leaving the individual hands free to adapt.
    /// Cannot be combined with hand locks. Uses the same deadlines, checks
    /// and cancellation behavior as [Self::run_with_reports].
    pub fn run_frequency(
        self,
        key: &str,
        target: f64,
        method: impl Into<Method>,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<FrequencyReport, String> {
        self.run_frequency_with(key, target, method, Update::Regret, cancel, notify)
    }

    /// As in [Self::run_frequency], with an explicit opening update.
    pub fn run_frequency_with(
        mut self,
        key: &str,
        target: f64,
        method: impl Into<Method>,
        update: Update,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<FrequencyReport, String> {
        let method = method.into();
        let goal = self.constrain(key, target, method.into(), update, true, cancel)?;
        let report = self.run_with_reports(method, cancel, notify)?;
        goal.finish(report, |r| &r.outcome.root_policy)
    }

    fn constrain(
        &mut self,
        key: &str,
        target: f64,
        method: Trial,
        update: Update,
        reports: bool,
        cancel: &AtomicBool,
    ) -> Result<Goal, String> {
        self.clock.check(cancel)?;
        let extra = additional(&self.layout, update);
        let bytes = self.estimate_rule(method, reports).saturating_add(extra);
        if bytes > self.limit_bytes {
            let detail = if reports { " with reports" } else { "" };
            return Err(format!(
                "compact frequency solve{detail} needs {bytes} bytes, above max_memory_mb"
            ));
        }
        let learner = match update {
            Update::Regret => Constraint::Regret(Box::new(Projection {
                rule: Opening::new(&self.layout, key, target)?,
                raw: vec![0.; self.root_policy.len()].into_boxed_slice(),
            })),
            Update::Mirror => Constraint::Mirror(Box::new(Mirror::new(&self.layout, key, target)?)),
        };
        let column = learner.opening().column();
        let weights = learner.opening().weights().to_vec();
        self.estimated_bytes += extra;
        self.chance_sums = vec![0.; chance(&self.layout)];
        self.frequency = Some(learner);
        Ok(Goal {
            update,
            column,
            target,
            weights,
        })
    }
}

impl Trial {
    /// Logical peak for [Self::run_frequency]. Includes the projection,
    /// constrained best response and f64 chance sums, without street reports.
    pub fn frequency_bytes(self, trainer: &Trainer) -> usize {
        self.frequency_bytes_with(trainer, Update::Regret)
    }

    /// Logical peak including the requested opening update.
    pub fn frequency_bytes_with(self, trainer: &Trainer, update: Update) -> usize {
        self.estimated_bytes(trainer)
            .saturating_add(additional(&trainer.layout, update))
    }

    /// Run the same opening constraint as [Trainer::run_frequency] and keep
    /// just the measured root. WOP-CFR uses its usual delayed average.
    pub fn run_frequency(
        self,
        trainer: Trainer,
        key: &str,
        target: f64,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<FrequencyReport<Outcome>, String> {
        self.run_frequency_with(trainer, key, target, Update::Regret, cancel, notify)
    }

    /// Keep only the measured root, choosing how the first decision learns.
    pub fn run_frequency_with(
        self,
        mut trainer: Trainer,
        key: &str,
        target: f64,
        update: Update,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<FrequencyReport<Outcome>, String> {
        let goal = trainer.constrain(key, target, self, update, false, cancel)?;
        let report = self.run(trainer, cancel, notify)?;
        goal.finish(report, |r| &r.root_policy)
    }
}

struct Goal {
    update: Update,
    column: usize,
    target: f64,
    weights: Vec<f64>,
}

impl Goal {
    fn finish<R>(
        self,
        report: R,
        policy: impl FnOnce(&R) -> &[f32],
    ) -> Result<FrequencyReport<R>, String> {
        let Self {
            update,
            column,
            target,
            weights,
        } = self;
        let row = &policy(&report)[column * weights.len()..][..weights.len()];
        let achieved = weights
            .iter()
            .zip(row)
            .map(|(w, p)| w * f64::from(*p))
            .sum::<f64>()
            / weights.iter().sum::<f64>();
        if !achieved.is_finite() || (achieved - target).abs() > 1e-6 {
            return Err("the opening rate is outside numerical tolerance".into());
        }
        Ok(FrequencyReport {
            update,
            report,
            column,
            target,
            achieved,
        })
    }
}

impl Projection {
    // Projection regret circuit (Farina, Kroer and Sandholm, arXiv:1811.02540).
    // For recommendation x and played y, d=x-y satisfies <d,u-y> <= 0 for
    // every feasible u under deal weights. Using h=g-max(0,<g,d>/||d||²)d
    // then bounds <g,u-y> by <h,u-x>. Each g here is a conditional payoff.
    // The input columns already contain opponent reach, and a hand-specific
    // constant cancels from regret. Subtract the first column for stability.
    pub fn adjust(
        &self,
        played: &[f32],
        values: &mut [f32],
        own: &[f32],
    ) -> Result<(), &'static str> {
        let n = own.len();
        let mut dot = 0.;
        let mut norm = 0.;
        let mass = self.rule.weights();
        for j in 0..values.len() {
            let i = j % n;
            let d = f64::from(self.raw[j]) - f64::from(played[j]);
            dot += f64::from(own[i]) * (f64::from(values[j]) - f64::from(values[i])) * d;
            norm += mass[i] * d * d;
        }
        // Do not amplify residual f32 normalization noise for an already
        // feasible recommendation.
        if dot > 0. && norm > 1e-14 * mass.iter().sum::<f64>() {
            let scale = dot / norm;
            for (j, q) in values.iter_mut().enumerate() {
                let d = f64::from(self.raw[j]) - f64::from(played[j]);
                *q = (f64::from(*q) - scale * self.rule.opponent_mass()[j % n] * d) as f32;
                if !q.is_finite() {
                    return Err("opening feedback exceeds f32 precision");
                }
            }
        }
        Ok(())
    }
}
