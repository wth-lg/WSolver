use super::{Combo, Hand, Schedule, Values};
use crate::postflop::update::Regret;

#[derive(Clone, Copy)]
pub(super) struct Discount {
    rule: Regret<f64>,
    strategy: f64,
}

impl Discount {
    pub(super) fn at(
        t: u32,
        horizon: u32,
        schedule: Option<Schedule>,
    ) -> Result<Self, &'static str> {
        if let Some(schedule) = schedule {
            let (rule, strategy) = schedule.coefficients(t, horizon)?;
            return Ok(Self { rule, strategy });
        }
        // Preserve the original Quick river indexing and arithmetic.
        let t = f64::from(t);
        let positive = t * t.sqrt();
        Ok(Self {
            rule: Regret::Signed {
                positive: positive / (1. + positive),
                negative: 0.5,
            },
            strategy: (t / (t + 1.)).powi(2),
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Choice<const N: usize> {
    pub len: usize,
    play: [f64; N],
    regret: [f64; N],
    sum: [f64; N],
}

impl<const N: usize> Choice<N> {
    pub fn new(len: usize) -> Self {
        let mut play = [0.; N];
        play[..len].fill(1. / len as f64);
        Self {
            len,
            play,
            regret: [0.; N],
            sum: [0.; N],
        }
    }

    #[inline]
    pub fn policy(&self, average: bool) -> [f64; N] {
        if !average {
            return self.play;
        }
        let total: f64 = self.sum.iter().sum();
        self.sum.map(|x| x / total)
    }

    fn update(&mut self, values: [f64; N], reach: f64, discount: Discount) {
        let base = dot(self.play, values);
        for (i, value) in values.into_iter().take(self.len).enumerate() {
            self.sum[i] = self.sum[i] * discount.strategy + reach * self.play[i];
            let r = self.regret[i];
            let delta = value - base;
            self.regret[i] = match discount.rule {
                Regret::Signed { positive, negative } => {
                    let keep = if r > 0. { positive } else { negative };
                    r * keep + delta
                }
                Regret::Clipped(keep) => (r * keep + delta).max(0.),
            };
        }
        let total: f64 = self.regret.iter().map(|r| r.max(0.)).sum();
        if total > 0. {
            self.play = self.regret.map(|r| r.max(0.) / total);
        } else {
            self.play[..self.len].fill(1. / self.len as f64);
        }
    }
}

fn dot<const N: usize>(a: [f64; N], b: [f64; N]) -> f64 {
    a.into_iter().zip(b).map(|(p, v)| p * v).sum()
}

impl Hand {
    pub(super) fn new(combo: Combo, sizes: usize) -> Self {
        Self {
            combo,
            prior: 0.,
            pairs: Vec::new(),
            open: Choice::new(1 + sizes),
            reply: [Choice::new(2); 3],
        }
    }

    // Given this hand, weight each opponent by chance and their actions.
    // All amounts here use the original pot as one unit.
    pub(super) fn values(
        &self,
        opponents: &[Hand],
        bets: &[f64],
        oop: bool,
        average: bool,
    ) -> Values {
        let mut v = Values::default();
        for pair in &self.pairs {
            let other = &opponents[pair.index as usize];
            let action = other.open.policy(average);
            let sign = f64::from(pair.sign);
            let showdown = 0.5 * (1. + sign);
            let checked = pair.mass * action[0];
            let can_bet = if oop { pair.mass } else { checked };
            v.open_mass += can_bet;
            v.open[0] += checked * showdown;
            for (i, &bet) in bets.iter().enumerate() {
                let called = showdown + sign * bet;
                let [fold, call] = other.reply[i].policy(average);
                v.open[i + 1] += can_bet * (fold + call * called);
                let facing = pair.mass * action[i + 1];
                v.reply_mass[i] += facing;
                v.call[i] += facing * called;
            }
        }
        // Choose whether to call only after summing over hidden hands.
        // OOP reaches these decisions by checking. IP faces an opening bet
        // on a separate branch from the opportunity to bet after a check.
        let mut response = 0.;
        let mut best_response = 0.;
        for i in 0..bets.len() {
            response += self.reply[i].policy(average)[1] * v.call[i];
            best_response += v.call[i].max(0.);
        }
        if oop {
            v.best = v.open[0] + best_response;
            v.open[0] += response;
        } else {
            v.best = v.open[0];
        }
        for &bet in &v.open[1..self.open.len] {
            v.best = v.best.max(bet);
        }
        v.ev = dot(self.open.policy(average), v.open);
        if !oop {
            v.ev += response;
            v.best += best_response;
        }
        v
    }

    pub(super) fn update(
        &mut self,
        opponents: &[Hand],
        bets: &[f64],
        oop: bool,
        discount: Discount,
    ) {
        let v = self.values(opponents, bets, oop, false);
        let reach = if oop { self.open.play[0] } else { 1. };
        for i in 0..bets.len() {
            self.reply[i].update([0., v.call[i]], reach, discount);
        }
        self.open.update(v.open, 1., discount);
    }
}
