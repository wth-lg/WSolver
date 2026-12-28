use super::{Draft, report::decimal};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use wsolver::equity::omaha::river::Progress;

#[derive(Default)]
pub(super) struct Meter {
    round: u32,
    checks: Vec<(u32, f64)>,
}

impl Meter {
    pub fn record(&mut self, p: Progress) {
        self.round = p.iterations;
        if let Some(gap) = p.exploitability_pct {
            self.checks.push((self.round, gap));
        }
    }
}

pub(super) struct Run {
    pub meter: Arc<Mutex<Meter>>,
    start: Instant,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            meter: Arc::default(),
            start: Instant::now(),
        }
    }
}

impl Run {
    pub fn show(&self, ui: &mut Ui, desk: Rect, draft: &Draft) {
        ui.ctx().request_repaint_after(Duration::from_millis(80));
        let limit = draft.rounds.trim().parse::<u32>().unwrap_or(1).max(1);
        let (round, checks) = {
            let meter = self.meter.lock().unwrap();
            (meter.round, meter.checks.clone())
        };
        let gap = checks.last().copied();
        let r = desk.shrink(26.);
        panel(ui, desk);
        readout(ui, r, "Omaha progress", || {
            let measured = gap.map_or_else(
                || "Waiting for the first gap measurement.".into(),
                |(k, v)| format!("Gap {} percent of pot at round {k}.", decimal(v, 5)),
            );
            format!(
                "Omaha river. {}. Round {round} of {limit}. {measured}",
                draft.method_label()
            )
        });
        let at = |y| pos2(r.left(), r.top() + y);
        let end = |y| pos2(r.right(), r.top() + y);
        heading(ui, at(15.), "Solving the river…", 22., TEXT);
        let elapsed = self.start.elapsed().as_secs_f32();
        let method = draft.method_label();
        right(
            ui,
            end(15.),
            match draft.seconds {
                Some(s) => format!("{method}  ·  {elapsed:.1} s of {s} s"),
                None => format!("{method}  ·  {elapsed:.1} s"),
            },
            15.,
            MINT,
        );
        let track = rect(r.left(), r.top() + 96., r.width(), 8.);
        label(ui, at(72.), format!("Round {round} of {limit}"), 15., TEXT);
        right(ui, end(72.), "Checks every 32 rounds", 14., MUTED);
        ui.painter().rect_filled(track, 4, LINE);
        let frac = (round as f32 / limit as f32).min(1.);
        if frac > 0. {
            ui.painter()
                .rect_filled(track.with_max_x(r.left() + frac * r.width()), 4, MINT);
        }
        label(ui, at(149.), "Last measured gap", 14., MUTED);
        heading(
            ui,
            at(183.),
            gap.map(|(_, x)| format!("{}% of pot", decimal(x, 5)))
                .unwrap_or_else(|| "Measuring…".into()),
            26.,
            TEXT,
        );
        right(ui, end(149.), "Target", 14., MUTED);
        right(
            ui,
            end(183.),
            format!(
                "{}% of pot",
                draft
                    .target
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .map_or_else(|| "—".into(), |v| super::solve::amount(v))
            ),
            17.,
            MINT,
        );

        let chart = r.with_min_y(r.top() + 221.).with_max_y(r.bottom() - 127.);
        ui.painter().rect_filled(chart, 10, WELL);
        if let Some((last, _)) = gap {
            let area = chart.shrink2(vec2(20., 24.));
            let peak = checks
                .iter()
                .map(|&(_, y)| y)
                .fold(0., f64::max)
                .max(f64::MIN_POSITIVE);
            for i in 0..=2 {
                let y = area.top() + area.height() * i as f32 / 2.;
                ui.painter().hline(area.x_range(), y, Stroke::new(1., LINE));
            }
            let first = checks[0].0;
            if checks.len() == 1 {
                ui.painter().text(
                    area.center(),
                    Align2::CENTER_CENTER,
                    "Waiting for the next gap check",
                    FontId::proportional(14.),
                    MUTED,
                );
            }
            let mut prev = None;
            for (round, y) in checks {
                let point = pos2(
                    area.left()
                        + area.width() * (round - first) as f32 / (last - first).max(1) as f32,
                    area.bottom() - area.height() * (y / peak) as f32,
                );
                if let Some(left) = prev {
                    ui.painter()
                        .line_segment([left, point], Stroke::new(2., MINT));
                }
                ui.painter().circle_filled(point, 3., MINT);
                prev = Some(point);
            }
            label(
                ui,
                chart.left_bottom() + vec2(0., 17.),
                format!("Gap at round {last}"),
                13.,
                MUTED,
            );
            right(
                ui,
                chart.right_bottom() + vec2(0., 17.),
                format!("Scale 0 to {}%", decimal(peak, 5)),
                13.,
                MUTED,
            );
        } else {
            ui.painter().text(
                chart.center(),
                Align2::CENTER_CENTER,
                "The first point appears after 32 rounds or at the limit.",
                FontId::proportional(15.),
                MUTED,
            );
        }
        heading(
            ui,
            pos2(r.left(), r.bottom() - 64.),
            "What does the gap mean?",
            16.,
            TEXT,
        );
        paragraph(
            ui,
            r.with_min_y(r.bottom() - 45.),
            "The solver checks how much each player could gain by changing strategy alone. The gap is the average of those gains. Smaller is better.",
            MUTED,
        );
    }
}
