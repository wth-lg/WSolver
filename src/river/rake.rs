use super::{NodeReport, Progress, RootValue, Stop, Trainer, live};
use crate::{
    equity::river::Terminal,
    navigation::{Choice, Next},
};

/// Cash postflop rules. The starting pot is gross, with nothing taken yet.
/// On a fold or showdown, take the smaller of the cap and the percentage
/// of `pot + 2 * min(committed)`. Uncalled chips return in full. Tied
/// hands split the remainder. There is no rounding to whole chips.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rake {
    rate: f64,
    cap: Option<f32>,
}

impl Rake {
    /// Pass 5 for 5%. The cap is in pot units. None leaves it uncapped,
    /// and either a zero cap or a zero percentage disables rake.
    pub fn new(percent: f32, cap: Option<f32>) -> Result<Self, String> {
        if !(0.0..=100.).contains(&percent) {
            return Err("expected a rake percentage from 0 to 100".into());
        }
        if cap.is_some_and(|c| !c.is_finite() || c < 0.) {
            return Err("expected a finite nonnegative rake cap".into());
        }
        Ok(Self {
            rate: f64::from(percent) / 100.,
            cap,
        })
    }

    pub(super) fn terminal(
        self,
        pot: f32,
        committed: [f32; 2],
        player: usize,
        c: &Choice,
    ) -> Terminal {
        let mut t = Terminal::new(pot, committed);
        t.committed[player] = c.action.amount;
        t.folder = (c.next == Next::Fold).then_some(player);
        t.deduction = self.deduction(pot, t.committed);
        t
    }

    #[inline]
    pub(crate) fn deduction(self, pot: f32, [a, b]: [f32; 2]) -> f32 {
        if self.rate == 0. || self.cap == Some(0.) {
            return 0.;
        }
        let matched = f64::from(pot) + 2. * f64::from(a.min(b));
        let fee = ((matched * self.rate) as f32).min(self.cap.unwrap_or(f32::INFINITY));
        // Rounding the full pot to the evaluator's f32 can exceed it at 100%.
        if f64::from(fee) > matched {
            fee.next_down()
        } else {
            fee
        }
    }
}

/// Estimates for one average profile, OOP then IP. Values and gains are
/// in chips from spot start, after rake. Reach and terminal deductions
/// use f32, so small differences can reflect floating-point error.
#[derive(Clone, Copy, Debug)]
pub struct RakedProgress {
    pub iterations: u32,
    pub seconds: f64,
    pub ev: [f64; 2],
    pub best_response_ev: [f64; 2],
    /// Gain from a unilateral deviation against the other's average, subject to locks.
    pub gain: [f64; 2],
    /// Mean of both gains as a percentage of the gross starting pot.
    pub mean_gain_pct: f64,
    /// Expected house take across legal deals and terminal actions, in chips.
    pub expected_rake: f64,
    /// Player EVs plus expected rake minus starting pot, in chips.
    /// This accounting residual is not an error bound on gains.
    pub balance_residual: f64,
}

impl RakedProgress {
    pub(super) fn no_rake(self) -> Progress {
        Progress {
            iterations: self.iterations,
            seconds: self.seconds,
            ev: self.ev,
            best_response_ev: self.best_response_ev,
            gain: self.gain,
            exploitability_pct: self.mean_gain_pct,
        }
    }
}

/// General-sum results, with the same node and action order as [Trainer::tree].
#[derive(Debug)]
pub enum RakedOutcome {
    Finished {
        progress: RakedProgress,
        stopped: Stop,
        /// Elapsed time including reports.
        seconds: f64,
        tree_nodes: usize,
        /// Average strategies and after-rake action EVs in chips.
        nodes: Vec<NodeReport>,
        root_values: Option<[Vec<RootValue>; 2]>,
        /// Conditional unilateral gains in chips, aligned with root_values.
        root_gains: Option<[Vec<Option<f64>>; 2]>,
    },
    Cancelled(RakedProgress),
}

impl Trainer {
    // Measure the house independently of rounded player values. A terminal's
    // probability includes both players' reach and excludes overlapping cards.
    pub(super) fn expected_rake(&mut self, rake: Rake) -> Result<f64, String> {
        if rake.rate == 0. || rake.cap == Some(0.) {
            return Ok(0.);
        }
        let mut total = 0.;
        let mut fees = 0.;
        for (d, s) in self.tree.decisions().iter().zip(&self.states) {
            let p = d.player;
            let n = s.reach[p].len();
            self.plan.masses(p, &s.reach[1 - p], &mut self.mass[..n])?;
            for (c, policy) in d.choices.iter().zip(s.policy.chunks_exact(n)) {
                if matches!(c.next, Next::Fold | Next::Showdown) {
                    let terminal = rake.terminal(self.tree.spot().pot, s.committed, p, c);
                    let weight = (0..n)
                        .map(|i| f64::from(s.reach[p][i]) * policy[i] * live(&self.mass[i]))
                        .sum::<f64>();
                    fees += weight * f64::from(terminal.deduction);
                    total += weight;
                }
            }
        }
        if total <= 0. {
            return Err("no live river terminals".into());
        }
        Ok(fees / total)
    }
}
