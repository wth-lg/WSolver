use super::*;

// Hundredths of a percent make the entry total exact, including 33.33 + 33.33 + 33.34.
pub(super) const FULL: u32 = 10_000;

pub(super) fn percent(text: &str) -> Option<u32> {
    // The editor retains one extra character to reject an overlong paste.
    if text.len() > 6 {
        return None;
    }
    let text = text.trim();
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.len() > 3
        || fraction.len() > 2
        || (whole.is_empty() && fraction.is_empty())
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let value = format!("{whole}{fraction:0<2}").parse().ok()?;
    (value <= FULL).then_some(value)
}

pub(super) fn unavailable(study: &Study, node: &Decision, hand: &Hand) -> Option<&'static str> {
    let n = node.actions.len();
    if !on_target(study) {
        Some("Provisional solve. Reach the target in Study before forecasting a mix.")
    } else if !study.solved.tree().spot().locks.is_empty() {
        Some("This solve has locked actions. Choose an unlocked study to forecast a mix.")
    } else if n < 2 {
        Some("This move is forced. Choose a decision with at least two actions.")
    } else if [
        node.line_probability,
        hand.deal_share,
        f64::from(hand.weight),
    ]
    .iter()
    .any(|p| !p.is_finite() || *p <= 0.)
    {
        Some("This hand does not reach the decision. Try an earlier decision in Study.")
    } else if hand.ev.len() != n
        || !hand.ev.iter().all(|ev| ev.is_finite())
        || hand.frequency.len() != n
        || !hand.frequency.iter().all(|p| (0.0..=1.).contains(p))
        || (hand.frequency.iter().sum::<f32>() - 1.).abs() > n as f32 * 2. * f32::EPSILON
    {
        Some("This hand needs a complete mix and a value for every action. Try another decision.")
    } else {
        None
    }
}

pub(super) struct Score {
    pub predicted: Vec<u32>,
    pub measured: Vec<f64>,
    pub points: f64,
    pub forecast_ev: f64,
    pub measured_ev: f64,
    pub cost: f64,
}

impl Score {
    // The screen checks the selected hand before offering entry. Normalize only
    // the report's f32 rounding residue, never an incomplete user prediction.
    pub(super) fn new(hand: &Hand, predicted: Vec<u32>) -> Self {
        let total: f64 = hand.frequency.iter().copied().map(f64::from).sum();
        let measured: Vec<_> = hand
            .frequency
            .iter()
            .map(|&p| f64::from(p) / total)
            .collect();
        let best = f64::from(hand.best_ev());
        let mut distance = 0.;
        let mut forecast_ev = 0.;
        let mut measured_ev = 0.;
        let mut cost = 0.;
        for (i, &guess) in predicted.iter().enumerate() {
            let q = f64::from(guess) / f64::from(FULL);
            let value = f64::from(hand.ev[i]);
            distance += (q - measured[i]).abs();
            forecast_ev += f64::from(guess) * value;
            measured_ev += f64::from(hand.frequency[i]) * value;
            cost += f64::from(guess) * (best - value);
        }
        Self {
            predicted,
            measured,
            points: 100. * distance / 2.,
            forecast_ev: forecast_ev / f64::from(FULL),
            measured_ev: measured_ev / total,
            cost: cost / f64::from(FULL),
        }
    }
}
