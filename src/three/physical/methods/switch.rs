//! A local substitution. Change the acting player's randomization at
//! this observation only. Every earlier and later decision stays fixed.
use super::Comparison;

#[derive(Clone, Copy, Debug)]
pub struct HandChange {
    /// Fraction of action probability that would need to move.
    pub distance: f64,
    /// Signed change in conditional net ticks. In each trial, switch to
    /// the other trial's mix against this trial's opponents.
    pub delta: [f64; 2],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Effect {
    /// This trial's share of hands that also reach the other decision.
    pub coverage: f64,
    /// Change given the decision, leaving all unmatched hands unchanged.
    pub here: f64,
    /// Change per starting deal, including board and history probability.
    pub from_start: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Shared {
    pub hands: usize,
    /// Mean action distance weighted by the smaller share for each hand,
    /// then normalized by total overlap.
    pub distance: f64,
    pub effects: [Effect; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Changes {
    /// Total variation of action frequencies, using each trial's own range.
    pub distance: f64,
    /// Sum of the smaller of the two shares for each possible hand.
    pub overlap: f64,
    /// No substitution to measure if the two ranges are disjoint.
    pub shared: Option<Shared>,
}

fn distance(x: &[f64], y: &[f64]) -> f64 {
    (0.5 * x.iter().zip(y).map(|(a, b)| (a - b).abs()).sum::<f64>()).min(1.)
}

impl Comparison {
    /// Index into the two aligned decision hand lists. Neither an absent
    /// hand nor an unused policy at an unreached observation can supply
    /// a strategy for this experiment.
    pub fn hand_change(&self, row: usize) -> Option<HandChange> {
        let [a, b] = self.trials();
        let x = a.analysis.decision.hands.get(row)?;
        let y = b.analysis.decision.hands.get(row)?;
        if x.share? <= 0. || y.share? <= 0. {
            return None;
        }
        let prices = [
            &a.analysis.prices[row].as_ref()?.after,
            &b.analysis.prices[row].as_ref()?.after,
        ];
        let mut delta = [0.; 2];
        for (i, (p, q)) in x.policy.iter().zip(&y.policy).enumerate() {
            delta[0] += (q - p) * prices[0][i];
            delta[1] += (p - q) * prices[1][i];
        }
        Some(HandChange {
            distance: distance(&x.policy, &y.policy),
            delta,
        })
    }

    /// None if either strategy never visits the decision. Switching costs
    /// and benefits are measured in ticks and include no other adaptations.
    pub fn changes(&self) -> Option<Changes> {
        let [a, b] = self.trials();
        let (x, y) = (&a.analysis.decision, &b.analysis.decision);
        let distance = distance(x.rates.as_ref()?, y.rates.as_ref()?);
        let mut effects = [Effect::default(); 2];
        let (mut overlap, mut total, mut hands) = (0., 0., 0);
        for (row, (p, q)) in x.hands.iter().zip(&y.hands).enumerate() {
            let Some(change) = self.hand_change(row) else {
                continue;
            };
            let shares = [p.share?, q.share?];
            let mass = shares[0].min(shares[1]);
            overlap += mass;
            hands += 1;
            total += mass * change.distance;
            for i in 0..2 {
                effects[i].coverage += shares[i];
                effects[i].here += change.delta[i] * shares[i];
            }
        }
        for (e, d) in effects.iter_mut().zip([x, y]) {
            e.coverage = e.coverage.min(1.);
            e.from_start = e.here * d.reach? * d.board_chance;
        }
        Some(Changes {
            distance,
            overlap: overlap.min(1.),
            shared: (overlap > 0.).then(|| Shared {
                hands,
                distance: (total / overlap).min(1.),
                effects,
            }),
        })
    }
}
