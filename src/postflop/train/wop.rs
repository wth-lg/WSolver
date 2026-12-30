use super::{Method, Outcome, Pass, Progress, Trainer, update::wop};
use std::sync::atomic::AtomicBool;

/// A one-shot update choice, including single-hand continuation prices. Checkpoints and prize
/// models accept only the regular [Method] choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trial {
    Regular(Method),
    /// [WOP-CFR](crate::postflop::update::wop) with a delayed average.
    Wop,
}

impl From<Method> for Trial {
    fn from(method: Method) -> Self {
        Self::Regular(method)
    }
}

impl Trial {
    /// Whether the run requires a third f32 array for predicted scores.
    pub fn predicts(self) -> bool {
        !matches!(self, Self::Regular(Method::Standard(_)))
    }

    /// The first round included in a measured strategy.
    pub fn first_average(self) -> u32 {
        match self {
            Self::Regular(_) => 1,
            Self::Wop => wop::FIRST_AVERAGE,
        }
    }

    pub(super) fn check_horizon(self, cap: u32) -> Result<(), String> {
        if self == Self::Wop && cap < self.first_average() {
            return Err(format!(
                "WOP-CFR needs at least {} rounds to measure a strategy",
                self.first_average()
            ));
        }
        Ok(())
    }

    /// Number of played policies in the average after completing this many rounds.
    pub fn averaged_rounds(self, completed: u32) -> u32 {
        completed.saturating_sub(self.first_average() - 1)
    }

    /// Logical peak bytes on the selected trainer. See [Trainer::estimated_bytes].
    pub fn estimated_bytes(self, trainer: &Trainer) -> usize {
        trainer.estimate_rule(self, false)
    }

    /// Run one fresh, unraked comparison. See [Trainer::run] and [Trainer::run_wop].
    pub fn run(
        self,
        trainer: Trainer,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Outcome, String> {
        match self {
            Self::Regular(method) => trainer.run(method, cancel, notify),
            Self::Wop => trainer.run_wop(cancel, notify),
        }
    }

    pub(super) fn pass(self, t: u32, cap: u32) -> Result<Pass, &'static str> {
        Ok(match self {
            Self::Regular(Method::Standard(schedule)) => Pass::Train(schedule.discount(t, cap)?),
            Self::Regular(Method::Predictive(rule)) => Pass::Predict(rule.coefficients(t)),
            Self::Wop => Pass::Wop(wop::Round::new(t)?),
        })
    }
}

impl Trainer {
    /// Estimate for [Self::run_wop], including one extra f32 per stored cell.
    pub fn estimated_bytes_for_wop(&self) -> usize {
        Trial::Wop.estimated_bytes(self)
    }

    /// Experimental, one-shot [WOP-CFR](crate::postflop::update::wop).
    /// As in [Self::run], both seats update every round. The first 500
    /// rounds count against both limits but contribute no strategy mass.
    /// Check both gains at 501, subsequent multiples of ten and the cap.
    /// A timeout before the first full check returns an error.
    pub fn run_wop(
        mut self,
        cancel: &AtomicBool,
        mut notify: impl FnMut(Progress),
    ) -> Result<Outcome, String> {
        self.clock.check(cancel)?;
        Trial::Wop.check_horizon(self.layout.tree().spot().max_iterations)?;
        self.prepare_run(Trial::Wop, false, cancel)?;
        self.run_inner(Trial::Wop, cancel, |p| notify(Progress::unraked(p)), None)
            .map(Outcome::unraked)
    }
}
