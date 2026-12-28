//! Whole-game comparisons belong to one trained profile, independent of the line on screen.
use super::{Profile, Screen};
use crate::desktop::{fields, paint::*};
use eframe::egui::*;
use wsolver::table::sampled::{
    Report,
    evaluate::{Interval, Options, Seat},
};

pub(super) const MAX_TRIES: u32 = 20_000_000;

pub(super) struct Panel {
    pub open: bool,
    fit: String,
    test: String,
    screen: Screen<Summary>,
}

struct Summary {
    fit: Interval,
    test: Interval,
    seats: Option<Vec<Seat>>,
    hands: usize,
    uniform: usize,
    retained: usize,
}

impl Panel {
    pub fn new(seats: usize) -> Self {
        let (fit, test) = if seats == 2 {
            (65_536, 524_288)
        } else {
            (8192, 65_536)
        };
        Self {
            open: false,
            fit: fit.to_string(),
            test: test.to_string(),
            screen: Screen::First,
        }
    }

    fn options(&self) -> Result<Options, String> {
        let parse = |s: &str| {
            if s.len() > 512 {
                return Err("Use short whole numbers for fit and test tries.");
            }
            s.trim()
                .parse::<u32>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or("Enter a positive whole number for each sample.")
        };
        let fit = parse(&self.fit)?;
        let test = parse(&self.test)?;
        if fit.saturating_add(test) > MAX_TRIES {
            return Err("Use at most 20 million tries across fit and test.".into());
        }
        Ok(Options {
            fit,
            test,
            threads: 4,
            max_memory_mb: 128,
        })
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Profile {
    pub(super) fn open_evaluation(&mut self) {
        self.evaluation.open = true;
        if matches!(self.evaluation.screen, Screen::First) && self.report.accepted > 0 {
            self.evaluation.screen = self.check();
        }
    }

    fn check(&self) -> Screen<Summary> {
        let options = match self.evaluation.options() {
            Ok(o) => o,
            Err(e) => return Screen::Error(e),
        };
        let report = self.report.clone();
        let tree = self.tree.clone();
        Screen::launch(move |cancel| {
            let result = report.evaluate(&tree, options, cancel)?.ok_or("Stopped")?;
            let rows = &result.choices;
            Ok(Summary {
                fit: result.fit,
                test: result.test,
                seats: result.seats,
                hands: rows.len(),
                uniform: rows
                    .iter()
                    .filter(|c| c.training.counterfactual == 0)
                    .count(),
                retained: rows.iter().filter(|c| c.action.is_none()).count(),
            })
        })
    }

    pub(super) fn evaluate(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) {
        let state = &mut self.evaluation;
        let detail = "Fitting alternatives and testing both plans on separate deals";
        if state
            .screen
            .running(ui, row, area, "Evaluating strategies…", detail)
        {
            return;
        }
        if button(ui, row.with_max_x(row.left() + 136.), "Back to hand", None) {
            state.open = false;
            ui.ctx().request_discard("Resume sampled hand");
            return;
        }
        let title = row.left_center() + vec2(158., 0.);
        heading(ui, title, "Wide ranges   /   Evaluation", 17., TEXT);
        if self.report.accepted > 0 {
            for (dx, name, value) in [
                (524., "Fit tries", &mut state.fit),
                (332., "Test tries", &mut state.test),
            ] {
                let x = row.right() - dx;
                label(ui, pos2(x, row.center().y), name, 14., MUTED);
                let field = rect(x + 68., row.top(), 110., row.height());
                if fields::input(ui, field, name, value, false) {
                    state.screen = Screen::Edited;
                }
            }
            let run = row.with_min_x(row.right() - 136.);
            if button(ui, run, "Run evaluation", Some(MINT)) {
                self.evaluation.screen = self.check();
                ui.ctx().request_discard("Start evaluation");
                return;
            }
        }

        let left = area.with_max_x(area.left() + area.width() * 0.57);
        let side = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, side);
        let r = left.shrink(18.);
        let at = |dy| r.min + vec2(0., dy);
        heading(ui, at(14.), "Estimated net chips per deal", 21., TEXT);
        label(
            ui,
            at(46.),
            "Measured from starting stacks over the whole game, across all hands.",
            14.,
            MUTED,
        );
        let result = match &state.screen {
            Screen::Ready(summary) => Some(summary.as_ref()),
            _ => None,
        };
        samples(ui, side.shrink(18.), &self.report, result);
        if let Some(seats) = result.and_then(|s| s.seats.as_deref()) {
            comparison(ui, r, seats);
        } else {
            let message = match &state.screen {
                Screen::Error(e) => e,
                Screen::Edited => "Run evaluation to compare strategies with these sample sizes.",
                Screen::Ready(s) if s.fit.accepted == 0 => {
                    "No fit deals accepted. Increase fit tries to select alternatives."
                }
                Screen::Ready(_) => {
                    "No test deals accepted. Increase test tries to measure changes."
                }
                _ => {
                    "No training deals accepted. Go back and edit the ranges so the seats can hold different cards."
                }
            };
            paragraph(ui, r.with_min_y(at(93.).y), message, GOLD);
            if self.report.accepted > 0 {
                let hint = "Use up to 20 million tries in total. For large tables, lower both counts to reduce work. Evaluation uses four workers and up to 128 MiB of extra memory.";
                paragraph(ui, r.with_min_y(at(173.).y), hint, MUTED);
            }
        }
    }
}

fn chips(x: f64) -> String {
    if x != 0. && !(0.000001..1_000_000.).contains(&x.abs()) {
        format!("{x:+.4e}")
    } else {
        format!("{x:+.6}")
    }
}

fn comparison(ui: &Ui, r: Rect, seats: &[Seat]) {
    let x = r.left();
    let step = ((r.height() - 206.) / seats.len() as f32).min(52.);
    let column = |i: usize| x + 44. + (r.width() - 52.) * (i + 1) as f32 / 4.;
    let header = r.top() + 86.;
    label(ui, pos2(x + 8., header), "Seat", 14., MUTED);
    for (i, title) in ["Trained", "Alternative", "Change", "Paired SE"]
        .iter()
        .enumerate()
    {
        right(ui, pos2(column(i), header), title, 14., MUTED);
    }
    for (i, seat) in seats.iter().enumerate() {
        let y = header + 14. + (i as f32 + 0.5) * step;
        let row = rect(x, y - step / 2., r.width(), step - 3.);
        ui.painter().rect_filled(row, 7, WELL);
        heading(ui, pos2(x + 14., y), i + 1, 15., TEXT);
        let change = seat.change.ticks;
        let color = if change < 0. {
            CORAL
        } else if change > 0. {
            BLUE
        } else {
            TEXT
        };
        let se = seat
            .change
            .standard_error
            .map(|v| chips(v).trim_start_matches('+').to_owned())
            .unwrap_or_else(|| "—".into());
        for (j, value) in [
            chips(seat.baseline.ticks),
            chips(seat.deviation.ticks),
            chips(change),
            se,
        ]
        .iter()
        .enumerate()
        {
            right(
                ui,
                pos2(column(j), y),
                value,
                15.,
                if j == 2 { color } else { TEXT },
            );
        }
    }
    let y = header + 24. + seats.len() as f32 * step;
    let meaning = "Only the seat in each row switches. Change is the alternative minus the trained plan on the same test deals. A gain is worth exploring. A loss favors the original plan on this sample.";
    paragraph(ui, r.with_min_y(y), meaning, TEXT);
    let error = if seats[0].change.standard_error.is_none() {
        "Only one test deal. Paired standard error needs at least two accepted deals."
    } else {
        "Paired standard error (SE) estimates how much the average change can vary across test samples. It treats both strategies as fixed."
    };
    paragraph(ui, r.with_min_y(y + 54.), error, MUTED);
}

fn samples(ui: &Ui, r: Rect, report: &Report, result: Option<&Summary>) {
    let at = |dy| r.min + vec2(0., dy);
    let end = |dy| pos2(r.right(), r.top() + dy);
    heading(ui, at(14.), "Samples", 19., TEXT);
    right(ui, end(14.), format!("Seed {}", report.seed), 14., TEXT);
    label(ui, at(54.), "Stage", 14., MUTED);
    let interval = |dy| end(dy) - vec2(108., 0.);
    right(ui, interval(54.), "Tries [start, end)", 14., MUTED);
    right(ui, end(54.), "Accepted", 14., MUTED);
    let line = |y, title: &str, range: &std::ops::Range<u64>, count: u32| {
        label(ui, at(y), title, 15., TEXT);
        right(
            ui,
            interval(y),
            format!("{} .. {}", range.start, range.end),
            15.,
            TEXT,
        );
        right(ui, end(y), count, 15., TEXT);
    };
    line(84., "Train", &report.proposals, report.accepted);
    if let Some(s) = result {
        line(114., "Fit", &s.fit.proposals, s.fit.accepted);
        line(144., "Test", &s.test.proposals, s.test.accepted);
    }
    paragraph(
        ui,
        r.with_min_y(at(171.).y),
        "End indices are excluded. Overlapping cards are rejected. Running the same setup, seed and budgets again reuses the same deals.",
        MUTED,
    );
    heading(ui, at(250.), "How it works", 17., TEXT);
    paragraph(
        ui,
        r.with_min_y(at(273.).y),
        "Fit picks an alternative for each seat against the trained opponents. Test scores both plans on separate deals. Betting ends preflop. No rake.",
        TEXT,
    );
    if let Some(s) = result {
        let coverage = format!("{} hands across decisions", s.hands);
        heading(ui, at(361.), coverage, 17., TEXT);
        let uniform = format!(
            "{} lacked training data and used equal frequencies.",
            s.uniform
        );
        let kept = format!(
            "{} lacked fit data and kept the trained strategy.",
            s.retained
        );
        paragraph(
            ui,
            r.with_min_y(at(387.).y),
            format!("{uniform}\n{kept}"),
            MUTED,
        );
    }
}
