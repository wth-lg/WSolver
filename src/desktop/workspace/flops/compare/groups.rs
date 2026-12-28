//! Excluded boards stay available for inspection with no weight in the strategy.
use super::super::{filters::texture, list::percent};
use crate::desktop::paint::*;
use chop_solver::cards::rank_char;
use eframe::egui::*;
use std::collections::BTreeMap;
use wsolver::reports::flops::{
    Flop, Pairing, Suits,
    strategy::{Report, Status, Strategy, drill::Set},
};

use crate::desktop::store::reports::{Entry, Grouping as By};
use std::sync::Arc;
use wsolver::reports::flops::strategy::archive::Comparison;

pub(super) struct Group {
    pub title: String,
    pub hint: &'static str,
    pub rows: Vec<usize>,
    pub complete: usize,
    pub weight: f64,
    pub mean: Option<Strategy>,
}

impl By {
    fn describe(self, f: &Flop) -> (String, &'static str) {
        let (pair, suits) = texture(f);
        match self {
            Self::Suits => (
                suits.into(),
                match f.suits {
                    Suits::Rainbow => "3 suits",
                    Suits::TwoTone => "2 suits",
                    Suits::Monotone => "1 suit",
                },
            ),
            Self::Pairing => (
                pair.into(),
                match f.pairing {
                    Pairing::Unpaired => "3 ranks",
                    Pairing::Pair => "2 ranks",
                    Pairing::Trips => "1 rank",
                },
            ),
            Self::High => (format!("{} high", rank_char(f.high_rank)), ""),
            Self::Boards => unreachable!(),
        }
    }

    fn groups(self, report: &Report) -> Vec<Group> {
        let mut buckets = BTreeMap::<_, Vec<usize>>::new();
        for (i, row) in report.rows.iter().enumerate() {
            let key = match self {
                Self::Boards => return Vec::new(),
                Self::Suits => row.flop.suits as u8,
                Self::Pairing => row.flop.pairing as u8,
                Self::High => 12 - row.flop.high_rank,
            };
            buckets.entry(key).or_default().push(i);
        }
        buckets
            .into_values()
            .map(|rows| {
                let (title, hint) = self.describe(&report.rows[rows[0]].flop);
                let live = rows.iter().filter_map(|&i| {
                    let row = &report.rows[i];
                    let Status::Complete(strategy) = &row.status else {
                        return None;
                    };
                    let weight = row.flop.probability * row.line_probability?;
                    (weight > 0.).then_some((weight, strategy))
                });
                let complete = live.clone().count();
                let weight: f64 = live.clone().map(|(w, _)| w).sum();
                let mean = (weight > 0.).then(|| {
                    let mut mix = Strategy {
                        ev: 0.,
                        frequencies: vec![0.; report.actions.len()],
                    };
                    // Keep the report's exact action columns, including distinct sizes.
                    for (w, strategy) in live {
                        let share = w / weight;
                        mix.ev += share * strategy.ev;
                        for (i, frequency) in mix.frequencies.iter_mut().enumerate() {
                            *frequency += share * strategy.frequencies[i];
                        }
                    }
                    mix
                });
                Group {
                    title,
                    hint,
                    rows,
                    complete,
                    weight,
                    mean,
                }
            })
            .collect()
    }
}

impl Group {
    pub fn labels(&self, ui: &Ui, at: Pos2, count: f32, weight: f32, report: &Report) {
        let y = at.y;
        let title_y = if self.hint.is_empty() { y } else { y - 10. };
        heading(ui, pos2(at.x, title_y), &self.title, 16., TEXT);
        if !self.hint.is_empty() {
            label(ui, at + vec2(0., 10.), self.hint, 13., MUTED);
        }

        let done = format!("{} of {}", self.complete, self.rows.len());
        let skipped = self.rows.len() - self.complete;
        if skipped == 0 {
            heading(ui, pos2(count, y), done, 15., TEXT);
        } else {
            let reason = self
                .rows
                .iter()
                .filter_map(|&i| {
                    Some(match report.rows[i].status {
                        Status::Complete(_) => return None,
                        Status::Blocked => "blocked",
                        Status::Expired => "timed out",
                        Status::Cancelled => "stopped",
                        Status::Unreached => "unreached",
                        Status::MissingEv => "without EV",
                        Status::Failed(_) => "failed",
                        Status::MissedTarget => "off target",
                    })
                })
                .reduce(|a, b| if a == b { a } else { "excluded" })
                .unwrap_or("excluded");
            heading(ui, pos2(count, y - 10.), done, 15., TEXT);
            label(
                ui,
                pos2(count, y + 10.),
                format!("{skipped} {reason}"),
                12.,
                GOLD,
            );
        }
        label(ui, pos2(weight, y - 10.), percent(self.weight), 13., TEXT);
        if report.reached_mass > 0. {
            let share = self.weight / report.reached_mass * 100.;
            let text = if share > 0. && share < 0.01 {
                "<0.01% of mix".into()
            } else if share > 99.99 && share < 100. {
                ">99.99% of mix".into()
            } else {
                format!("{share:.2}% of mix")
            };
            label(ui, pos2(weight, y + 10.), text, 12., MUTED);
        }
    }
}

pub(super) struct Results {
    pub set: Set,
    pub practice: Option<super::practice::Session>,
    pub by: By,
    pub cache: Result<Arc<Vec<u8>>, String>,
    pub marker: Option<String>,
    pub reopened: Option<Entry>,
    pub groups: Vec<Group>,
    pub focus: Option<usize>,
}

impl Results {
    pub fn new(comparison: Comparison) -> Self {
        Self {
            set: comparison.set,
            cache: comparison.cache.map(Arc::new),
            marker: None,
            reopened: None,
            practice: None,
            by: By::Boards,
            groups: vec![],
            focus: None,
        }
    }

    // The same physical boards form the same buckets on every line.
    pub fn regroup(&mut self, decision: usize) {
        self.groups = self.by.groups(&self.set.batch().reports[decision]);
    }

    pub fn tabs(&mut self, ui: &Ui, p: Pos2, decision: usize) {
        let mut x = p.x;
        for (by, name, width) in [
            (By::Boards, "Boards", 80.),
            (By::Suits, "Suits", 65.),
            (By::Pairing, "Pairing", 80.),
            (By::High, "High card", 96.),
        ] {
            let cell = rect(x, p.y - 16., width, 32.);
            if button(ui, cell, name, (self.by == by).then_some(MINT)) {
                self.by = by;
                self.regroup(decision);
                self.focus = None;
                ui.ctx().request_discard("Change flop grouping");
            }
            x += width + 6.;
        }
    }

    pub fn heading(&self) -> &'static str {
        match self.by {
            By::Boards => "BOARDS",
            By::Suits => "SUITS",
            By::Pairing => "PAIRING",
            By::High => "HIGH CARD",
        }
    }
}

#[test]
fn groups_recombine_at_the_shove_response() -> Result<(), String> {
    use super::super::{SAMPLE, example};
    use chop_solver::cards::parse_board;
    let tree = example().tree()?;
    let boards = SAMPLE.map(|s| parse_board(s).unwrap().try_into().unwrap());
    let report = wsolver::reports::flops::strategy::compare(
        tree.spot(),
        &boards,
        &["allin"],
        60.,
        |step| step.completed < 3,
    )?;
    let groups = By::Suits.groups(&report);
    // The last two picks are stopped and blocked. Both remain inspectable.
    assert_eq!(groups.iter().map(|g| g.rows.len()).sum::<usize>(), 5);
    assert_eq!(groups.iter().map(|g| g.complete).sum::<usize>(), 3);
    let mean = report.mean.unwrap();
    let combine = |value: fn(&Strategy) -> f64| {
        groups
            .iter()
            .map(|g| g.weight * value(g.mean.as_ref().unwrap()))
            .sum::<f64>()
            / report.reached_mass
    };
    assert!((combine(|m| m.ev) - mean.ev).abs() < 1e-12);
    assert!((combine(|m| m.frequencies[1]) - mean.frequencies[1]).abs() < 1e-12);
    Ok(())
}
