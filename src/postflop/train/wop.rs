use super::{Method, Outcome, Pass, Progress, Trainer, update::wop};
use std::sync::atomic::AtomicBool;

// Only regular methods can enter a checkpoint or a payout solve.
#[derive(Clone, Copy)]
pub(super) enum Rule {
    Regular(Method),
    Wop,
}

impl From<Method> for Rule {
    fn from(method: Method) -> Self {
        Self::Regular(method)
    }
}

impl Rule {
    pub(super) fn predicts(self) -> bool {
        !matches!(self, Self::Regular(Method::Standard(_)))
    }

    pub(super) fn first_average(self) -> u32 {
        match self {
            Self::Regular(_) => 1,
            Self::Wop => wop::FIRST_AVERAGE,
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
        self.estimate_rule(Rule::Wop, false)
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
        if self.layout.tree().spot().max_iterations < wop::FIRST_AVERAGE {
            return Err(format!(
                "WOP-CFR needs at least {} rounds to measure a strategy",
                wop::FIRST_AVERAGE
            ));
        }
        self.prepare_run(Rule::Wop, false, cancel)?;
        self.run_inner(Rule::Wop, cancel, |p| notify(Progress::unraked(p)), None)
            .map(Outcome::unraked)
    }
}
