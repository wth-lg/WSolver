//! Independent strategy restrictions at a private decision. A fixed
//! percentage for one hand is distinct from a frequency across a range.
mod bind;
pub(super) use bind::Entry;
pub use bind::{Bindings, Rule, Share};

const OPEN: u16 = u16::MAX;
const WHOLE: u16 = 10_000;

/// The tree has at most seven actions. Reserve the specified basis points
/// on each fixed action, leaving the other actions to share the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mix {
    bp: [u16; 7],
    width: u8,
    residual: u16,
}

impl Mix {
    /// A missing value leaves the action open. Zero forbids the action.
    /// A sole remaining action is determined by the probability budget.
    pub fn new(shares: &[Option<u16>]) -> Result<Self, &'static str> {
        if !(2..=7).contains(&shares.len()) {
            return Err("specify two through seven action shares");
        }
        let mut mix = Self {
            bp: [OPEN; 7],
            width: shares.len() as u8,
            residual: WHOLE,
        };
        let mut free = 0;
        for (i, p) in shares.iter().enumerate() {
            if let Some(bp) = p {
                mix.residual = mix
                    .residual
                    .checked_sub(*bp)
                    .ok_or("fixed shares exceed 100%")?;
                mix.bp[i] = *bp;
            } else {
                free += 1;
            }
        }
        if free == 0 && mix.residual > 0 {
            return Err("the fixed shares must add up to 100% or leave an action open");
        }
        if free == shares.len() {
            return Err("specify at least one fixed share");
        }
        if free == 1 || mix.residual == 0 {
            for v in &mut mix.bp[..shares.len()] {
                if *v == OPEN {
                    *v = mix.residual;
                }
            }
            mix.residual = 0;
        }
        Ok(mix)
    }

    pub fn shares(&self) -> impl ExactSizeIterator<Item = Option<u16>> + '_ {
        self.bp[..self.width as usize]
            .iter()
            .map(|&x| (x != OPEN).then_some(x))
    }

    pub fn fully_fixed(&self) -> bool {
        self.residual == 0
    }

    /// Turn free-action scores or accumulated probabilities into a legal
    /// policy. Uniform on the free actions if no score is positive.
    pub fn distribute(&self, weights: &mut [f64]) -> Result<(), &'static str> {
        self.check(weights)?;
        self.fill(weights);
        Ok(())
    }

    fn check(&self, row: &[f64]) -> Result<(), &'static str> {
        if row.len() != usize::from(self.width) || !row.iter().all(|v| v.is_finite()) {
            return Err("give a finite value for each action");
        }
        Ok(())
    }

    fn fill(&self, row: &mut [f64]) {
        let mut scale = 0f64;
        let mut count = 0;
        for (&x, p) in row.iter().zip(self.shares()) {
            if p.is_none() {
                scale = scale.max(x);
                count += 1;
            }
        }
        let total = if scale > 0. {
            row.iter()
                .zip(self.shares())
                .filter(|(_, p)| p.is_none())
                .map(|(x, _)| x.max(0.) / scale)
                .sum()
        } else {
            count as f64
        };
        for (x, p) in row.iter_mut().zip(self.shares()) {
            *x = match p {
                Some(v) => fraction(v),
                None => {
                    fraction(self.residual) * if scale > 0. { x.max(0.) / scale } else { 1. }
                        / total
                }
            };
        }
    }

    /// Value of the best permitted deviation given a continuation value
    /// for each action. This still mixes the reserved actions.
    pub fn best(&self, values: &[f64]) -> Result<f64, &'static str> {
        self.check(values)?;
        let fixed = self.base(values);
        if self.fully_fixed() {
            return Ok(bounded(fixed));
        }
        let best = values
            .iter()
            .zip(self.shares())
            .filter_map(|(&v, p)| p.is_none().then_some(v))
            .fold(f64::NEG_INFINITY, f64::max);
        Ok(bounded(fixed + fraction(self.residual) * best))
    }

    fn base(&self, values: &[f64]) -> f64 {
        values
            .iter()
            .zip(self.shares())
            .filter_map(|(v, p)| p.map(|p| fraction(p) * v))
            .sum()
    }

    /// Convert action utilities to values of pure choices in the restricted
    /// game. At a free choice, take its action with all residual mass.
    /// Fixed entries use the current value, so their regret stays zero.
    pub fn choices(&self, values: &mut [f64], current: f64) -> Result<(), &'static str> {
        self.check(values)?;
        if !current.is_finite() {
            return Err("give a finite current value");
        }
        let fixed = self.base(values);
        for (x, p) in values.iter_mut().zip(self.shares()) {
            *x = if p.is_some() {
                current
            } else {
                bounded(fixed + fraction(self.residual) * *x)
            };
        }
        Ok(())
    }
}

// A convex combination of finite values is finite. When all actions
// pay near f64::MAX, rounding the individual shares can overflow the sum.
fn bounded(value: f64) -> f64 {
    value.clamp(f64::MIN, f64::MAX)
}

fn fraction(x: u16) -> f64 {
    f64::from(x) / f64::from(WHOLE)
}

impl Entry {
    pub(super) fn hand(&self, offset: usize) -> usize {
        self.first - offset
    }

    fn index(&self, offset: usize, i: usize) -> usize {
        self.hand(offset) + i * usize::from(self.stride)
    }

    fn read(&self, offset: usize, data: &[f64]) -> [f64; 7] {
        let mut row = [0.; 7];
        for (i, v) in row[..self.mix.width as usize].iter_mut().enumerate() {
            *v = data[self.index(offset, i)];
        }
        row
    }

    fn write(&self, offset: usize, data: &mut [f64], row: &[f64]) {
        for (i, &v) in row.iter().enumerate() {
            data[self.index(offset, i)] = v;
        }
    }

    pub(super) fn distribute(&self, offset: usize, data: &mut [f64]) {
        let mut row = self.read(offset, data);
        let v = &mut row[..self.mix.width as usize];
        self.mix.fill(v);
        self.write(offset, data, v);
    }

    pub(super) fn choices(
        &self,
        offset: usize,
        actions: &mut [f64],
        current: f64,
    ) -> Result<(), String> {
        let mut row = self.read(offset, actions);
        let v = &mut row[..self.mix.width as usize];
        self.mix.choices(v, current)?;
        self.write(offset, actions, v);
        Ok(())
    }

    pub(super) fn best(&self, offset: usize, actions: &[f64]) -> Result<f64, String> {
        let row = self.read(offset, actions);
        Ok(self.mix.best(&row[..self.mix.width as usize])?)
    }
}

impl Bindings {
    pub(super) fn distribute(&self, data: &mut [f64]) {
        for row in &self.rows {
            row.distribute(0, data);
        }
    }
}
