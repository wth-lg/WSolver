use super::{Draft, method::RULES, report::decimal};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use wsolver::{
    Stop,
    equity::omaha::river::{self, Control},
};

#[derive(Clone, Copy)]
struct Score {
    rounds: u32,
    stop: Stop,
    gap: f64,
    ev: [f64; 2],
    elapsed: Duration,
}

#[derive(Default, Clone)]
struct State {
    scores: Vec<Score>,
    round: u32,
}

#[derive(Default, Clone)]
pub(super) struct Comparison(Arc<Mutex<State>>);

impl Comparison {
    pub fn run(&self, draft: &Draft, cancel: &AtomicBool) -> Result<(), String> {
        let req = draft.request()?;
        for (schedule, _, _) in RULES {
            if cancel.load(Ordering::Relaxed) {
                return Err("Comparison cancelled.".into());
            }
            let control = Control {
                schedule,
                cancel: Some(cancel),
                time_limit: draft.seconds.map(Duration::from_secs),
            };
            let start = Instant::now();
            let result = river::solve_controlled(req.spot(), req.options, control, |p| {
                self.0.lock().unwrap().round = p.iterations
            })?
            .ok_or("Comparison cancelled.")?;
            let score = Score {
                rounds: result.iterations,
                stop: result.stopped,
                gap: result.exploitability_pct,
                ev: result.ev,
                elapsed: start.elapsed(),
            };
            // Each result can contain over a million rows.
            drop(result);
            let mut state = self.0.lock().unwrap();
            state.scores.push(score);
            state.round = 0;
        }
        Ok(())
    }

    pub fn show(&self, ui: &Ui, desk: Rect, draft: &Draft, running: bool) -> Option<usize> {
        if running {
            ui.ctx().request_repaint_after(Duration::from_millis(90));
        }
        let State { scores, round } = self.0.lock().unwrap().clone();
        let r = desk.shrink(22.);
        panel(ui, desk);
        let at = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.top() + y);
        heading(ui, at(0., 15.), "Method comparison", 21., TEXT);
        let status = if running {
            format!("{} of 7 finished", scores.len())
        } else {
            "7 runs complete".into()
        };
        right(ui, at(1., 15.), &status, 15., MINT);
        let limit = draft.seconds.map_or_else(
            || "No time limit".to_owned(),
            |s| format!("{s} s limit per method"),
        );
        let workers = draft.threads.trim().parse::<usize>().unwrap_or_default();
        let maximum = draft.rounds.trim().parse::<u32>().unwrap_or_default();
        let note = format!("{limit}  ·  Workers {workers}  ·  Round limit {maximum}");
        label(ui, at(0., 53.), &note, 14., MUTED);
        readout(ui, r.with_max_y(r.top() + 70.), "Comparison status", || {
            format!("Method comparison. {status}. {note}")
        });
        for (x, label_text) in [
            (0.26, "Stop"),
            (0.4, "Rounds"),
            (0.59, "Gap (% pot)"),
            (0.765, "Time"),
        ] {
            right(ui, at(x, 97.), label_text, 13., MUTED);
        }
        label(ui, at(0., 97.), "Method", 13., MUTED);
        let row = ((r.height() - 206.) / 7.).min(60.);
        for (i, (_, method, _)) in RULES.into_iter().enumerate() {
            let y = 113. + i as f32 * row;
            let area = rect(r.left(), r.top() + y, r.width(), row - 4.);
            let center = y + area.height() / 2.;
            let active = i == scores.len() && running;
            if active || i % 2 == 0 {
                ui.painter().rect_filled(
                    area.expand2(vec2(6., 0.)),
                    6,
                    if active { rgb(25, 55, 62) } else { WELL },
                );
            }
            heading(ui, at(0., center), method, 15., TEXT);
            let Some(s) = scores.get(i) else {
                if active {
                    let text = format!("Completed rounds  ·  {round}");
                    label(ui, at(0.19, center), &text, 14., MINT);
                    readout(ui, area, ("Running", i), || format!("{method}. {text}"));
                } else {
                    label(ui, at(0.19, center), "Waiting", 14., MUTED);
                }
                continue;
            };
            let (why, color) = match s.stop {
                Stop::Target => ("Target", MINT),
                Stop::Deadline => ("Time", GOLD),
                _ => ("Rounds", TEXT),
            };
            let gap = decimal(s.gap, 6);
            let t = s.elapsed.as_secs_f64();
            let time = if t >= 1. {
                format!("{t:.2} s")
            } else {
                format!("{:.2} ms", t * 1000.)
            };
            right(ui, at(0.26, center), why, 14., color);
            right(ui, at(0.4, center), s.rounds, 14., TEXT);
            right(ui, at(0.59, center), &gap, 14., TEXT);
            right(ui, at(0.765, center), &time, 14., TEXT);
            readout(
                ui,
                area.with_max_x(at(0.78, center).x),
                ("River score", i),
                || {
                    format!(
                        "{method}. Stop {why}. {} rounds. Gap {gap} percent of pot. OOP EV {}, IP EV {}. Time {time}.",
                        s.rounds,
                        decimal(s.ev[0], 6),
                        decimal(s.ev[1], 6)
                    )
                },
            );
            if !running
                && button(
                    ui,
                    area.with_min_x(at(0.80, center).x).shrink2(vec2(0., 2.)),
                    &format!("Solve {method}"),
                    None,
                )
            {
                return Some(i);
            }
        }
        let foot = r.with_min_y(r.bottom() - 73.);
        heading(
            ui,
            foot.min + vec2(0., 10.),
            "How to read this table",
            16.,
            MINT,
        );
        let help = "Lower gaps mean less room for either player to improve. Each method runs once. Times vary. Choose Solve to run that method again and explore the hands.";
        paragraph(ui, foot.with_min_y(foot.top() + 28.), help, MUTED);
        readout(ui, foot, "Comparison help", || help.to_owned());
        None
    }
}
