//! An observation consists of its denominator, the played mixture,
//! then each weighted action value. The centered covariance yields
//! paired errors for ratios without treating actions as independent.

use crate::table::MAX_SIZES;
pub(super) const K: usize = MAX_SIZES + 3;
pub(super) const N: usize = K + 2;

/// Whole-hand value or difference in ticks. Error is the approximate
/// standard error for independent draws at fixed strategies. It omits
/// training uncertainty and changes to the allowed game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    pub ticks: f64,
    pub error: Option<f64>,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub(in crate::table::external::board) struct Moments {
    mean: [f64; N],
    centered: [[f64; N]; N],
    count: u32,
}

impl Moments {
    /// Extend one observation by identical copies. A missing hand
    /// stays missing. The centered sums are already all zero.
    pub(super) fn repeat_first(&mut self, draws: u32) {
        debug_assert!(self.count <= 1);
        if self.count == 1 {
            self.count = draws;
        }
    }

    pub(in crate::table::external::board) fn add(&mut self, x: &[f64]) {
        if x[0] <= 0. {
            return;
        }
        self.count += 1;
        let n = f64::from(self.count);
        for j in 0..x.len() {
            let diff = x[j] - self.mean[j];
            self.mean[j] += diff / n;
            for (c, (&v, &m)) in self.centered[j][..=j]
                .iter_mut()
                .zip(x.iter().zip(&self.mean))
            {
                *c += diff * (v - m);
            }
        }
    }
    pub(in crate::table::external::board) fn mass(&self) -> f64 {
        self.mean[0] * f64::from(self.count)
    }
    pub(in crate::table::external::board) fn effective(&self) -> f64 {
        if self.count == 0 {
            return 0.;
        }
        let n = f64::from(self.count);
        self.mass().powi(2) / (self.centered[0][0] + n * self.mean[0].powi(2))
    }
    pub(in crate::table::external::board) fn estimate(
        &self,
        draws: u32,
        i: usize,
        subtract: Option<usize>,
    ) -> Option<Figure> {
        let j = subtract.unwrap_or(0);
        if self.count == 0 {
            return None;
        }
        let y = self.mean[i] - if j > 0 { self.mean[j] } else { 0. };
        let ticks = y / self.mean[0];
        let c = &self.centered;
        let mut numerator = c[i][i];
        let mut cross = c[i][0];
        if j > 0 {
            numerator += c[j][j] - 2. * c[i.max(j)][i.min(j)];
            cross -= c[j][0];
        }
        // Zero-weight draws add exactly zero residual. Use all draws
        // for the finite-sample correction, including those zeros.
        let error = (self.count >= 2).then(|| {
            let residual = numerator + ticks * (ticks * c[0][0] - 2. * cross);
            let n = f64::from(draws);
            (residual.max(0.) * n / (n - 1.)).sqrt() / self.mass()
        });
        Some(Figure { ticks, error })
    }
}
