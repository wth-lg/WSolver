use std::sync::atomic::AtomicBool;
use wsolver::table::train::{PrizeOptions, Report};
use wsolver::table::{Tree, deals, train};

pub(super) struct Payouts {
    pub enabled: bool,
    pub text: String,
}

impl Default for Payouts {
    fn default() -> Self {
        Self {
            enabled: false,
            text: "60, 40".into(),
        }
    }
}

impl Payouts {
    pub fn parse(text: &str, seats: usize) -> Result<Vec<f64>, String> {
        let mut prizes = Vec::with_capacity(seats);
        for token in text.split(',') {
            if prizes.len() == seats {
                return Err(format!("Enter at most {seats} prizes, one for each place."));
            }
            let value = token.trim().parse::<f64>().ok()
                .filter(|v| (0.0..=1e300).contains(v))
                .ok_or("Use nonnegative prizes up to 1e300. Separate places with commas, like 60, 40, 0.")?;
            if prizes.last().is_some_and(|&last| value > last) {
                return Err("List prizes from highest to lowest. Equal prizes are allowed.".into());
            }
            prizes.push(value);
        }
        prizes.resize(seats, 0.);
        Ok(prizes)
    }
}

pub(super) struct Settings {
    pub rounds: u32,
    pub target: f64,
    pub payouts: Option<Vec<f64>>,
}

impl Settings {
    pub fn solve(
        &self,
        tree: &Tree,
        table: &deals::Table,
        cancel: &AtomicBool,
    ) -> Result<(Report, Vec<f64>), String> {
        if let Some(payouts) = &self.payouts {
            let options = PrizeOptions {
                max_iterations: self.rounds,
                target_prize: Some(self.target),
                ..Default::default()
            };
            let prizes =
                train::solve_prizes(tree, table, payouts, options, cancel)?.ok_or("Stopped")?;
            Ok((prizes.changes, prizes.baseline))
        } else {
            let options = train::Options {
                max_iterations: self.rounds,
                target_ticks: Some(self.target),
                ..Default::default()
            };
            let report = train::solve(tree, table, options, cancel)?.ok_or("Stopped")?;
            Ok((report, Vec::new()))
        }
    }
}
