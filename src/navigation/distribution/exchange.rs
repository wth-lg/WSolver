//! Exchange two actions at fixed continuations, using the same mass in both directions.
use super::{Card, Solved};

/// One live opening hand. Pairs are the constrained action and its alternative.
#[derive(Clone, Copy, Debug)]
pub struct ExchangeHand {
    pub cards: [Card; 2],
    /// Fraction of all compatible deals containing this hand.
    pub share: f64,
    /// Frequencies conditional on this hand.
    pub rates: [f64; 2],
    /// Measured action EVs in chips conditional on this hand.
    pub values: [f64; 2],
}

impl ExchangeHand {
    /// Legal deal mass available to give up the constrained action.
    pub fn give(&self) -> f64 {
        self.share * self.rates[0].min(1. - self.rates[1])
    }
    /// Legal deal mass available to replace the alternative.
    pub fn take(&self) -> f64 {
        self.share * self.rates[1].min(1. - self.rates[0])
    }

    fn shift(self, amount: f64) -> ExchangeHand {
        let [a, b] = self.rates;
        let d = amount / self.share;
        ExchangeHand {
            rates: [(a + d).clamp(0., 1.), (b - d).clamp(0., 1.)],
            ..self
        }
    }
}

/// A swap at the opening decision. Later decisions and the opponent's play
/// stay fixed. Neither the solved strategy nor the decision reports change.
#[derive(Debug)]
pub struct OpeningExchange {
    hands: Vec<ExchangeHand>,
}

#[derive(Clone, Copy, Debug)]
pub struct Exchange {
    /// Fraction of compatible deals moved in each direction.
    pub amount: f64,
    /// Updated hands, giver first and receiver second.
    pub after: [ExchangeHand; 2],
    /// Each hand's contribution to the opening player's change in EV,
    /// in chips per deal across the whole range. Sum for the net change.
    pub changes: [f64; 2],
}

impl OpeningExchange {
    /// In native order with hands lacking compatible opponent cards omitted.
    pub fn hands(&self) -> &[ExchangeHand] {
        &self.hands
    }

    /// Give up the constrained action on hand `from` and use it instead on
    /// hand `to`. The alternative moves in the opposite direction. All other
    /// probabilities remain unchanged. Indices refer to [Self::hands].
    ///
    /// Use at most min(giver.give(), receiver.take()) of all compatible
    /// deals in each direction. The two hands can have very different
    /// weights, so the changes to their own percentages usually differ.
    pub fn transfer(&self, from: usize, to: usize, amount: f64) -> Result<Exchange, &'static str> {
        if from == to {
            return Err("choose two different opening hands");
        }
        let get = |i: usize| self.hands.get(i).copied().ok_or("unknown opening hand");
        let (a, b) = (get(from)?, get(to)?);
        if !(0.0..=a.give().min(b.take())).contains(&amount) {
            return Err("exchange exceeds the available deal shares");
        }
        Ok(Exchange {
            amount,
            after: [a.shift(-amount), b.shift(amount)],
            changes: [
                amount * (a.values[1] - a.values[0]),
                amount * (b.values[0] - b.values[1]),
            ],
        })
    }
}

impl Solved {
    /// Price a redistribution within a measured opening-frequency solve.
    /// Supply the exact key of one other move. Even on menus with three or
    /// more choices, this swap keeps *every* opening frequency fixed.
    /// The result only describes play against the measured replies. A fresh
    /// solve or a best response can have different continuation values.
    pub fn opening_exchange(&self, alternative: &str) -> Result<OpeningExchange, String> {
        let target = self
            .opening_rate()
            .ok_or("solve an overall opening rate first")?;
        let root = self.distribution(0)?.ok_or("no legal opening deals")?;
        let k = target.column;
        let j = root.decision.choice(alternative)?.column;
        if j == k {
            return Err("choose another opening action".into());
        }
        let mut hands = Vec::with_capacity(root.hands[0].len());
        for (hand, row) in root.hands[0].iter().zip(&root.report.combos) {
            if hand.probability <= 0. {
                continue;
            }
            let (Some(a), Some(b)) = (row.ev[k], row.ev[j]) else {
                return Err("missing opening action value".into());
            };
            let rates = [row.strategy[k], row.strategy[j]];
            if !rates.iter().all(|p| (0.0..=1.).contains(p)) || !a.is_finite() || !b.is_finite() {
                return Err("invalid opening measurement".into());
            }
            hands.push(ExchangeHand {
                cards: hand.combo.cards,
                share: hand.probability,
                rates: rates.map(f64::from),
                values: [a, b].map(f64::from),
            });
        }
        Ok(OpeningExchange { hands })
    }
}
