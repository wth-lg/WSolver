mod hand;
mod worker;
pub(super) use hand::Decision;

use super::{
    Job, PRIZE_TARGET, Spot, Stop, announce, decimal,
    training::{RULES, Training, hint, order_name},
    view::shortcut,
};
use crate::desktop::{model::schedule_name, paint::*};
use eframe::egui::*;
use std::{
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver},
    },
    time::Duration,
};
use worker::Row;

pub(super) enum Action {
    Stay,
    Back,
    Use(Training),
}

pub(super) struct Sheet {
    training: Training,
    hand: Option<Decision>,
    prizes: bool,
    job: Option<Job<()>>,
    rx: Receiver<Row>,
    rows: Vec<Row>,
    error: Option<String>,
    stopping: bool,
}

impl Row {
    fn status(&self) -> (&'static str, Color32) {
        match self.stop {
            Stop::Target => ("Met goal", MINT),
            Stop::Iterations => ("Round limit", GOLD),
            Stop::Deadline => ("Time limit", GOLD),
            Stop::Terminal => ("No betting", TEXT),
        }
    }

    fn time(&self) -> String {
        let s = self.elapsed.as_secs_f64();
        if s >= 1. {
            format!("{s:.2} s")
        } else if s >= 0.001 {
            format!("{:.1} ms", s * 1e3)
        } else {
            format!("{:.0} µs", s * 1e6)
        }
    }
}

impl Sheet {
    pub fn new(ctx: &Context, spot: Spot, prizes: bool, hand: Option<Decision>) -> Self {
        let key = hand.as_ref().map(|h| h.key.clone());
        let training = spot.training;
        let (tx, rx) = mpsc::channel();
        let job = Job::spawn(ctx.clone(), move |cancel| {
            worker::run(spot, prizes, key, tx, cancel)
        });
        let (job, error) = match job {
            Ok(job) => (Some(job), None),
            Err(e) => (None, Some(e)),
        };
        Self {
            training,
            hand,
            prizes,
            job,
            rx,
            rows: Vec::new(),
            error,
            stopping: false,
        }
    }

    fn table(&mut self, ui: &Ui, r: Rect, spot: &Spot) {
        let scores = if self.prizes { "Mean gain" } else { "Pot gap" };
        let goal = if self.prizes {
            format!("{PRIZE_TARGET} prizes")
        } else {
            format!("{}% of pot", spot.target)
        };
        let conditions = format!(
            "{}  ·  Up to {} rounds  ·  Goal {goal}",
            order_name(self.training.order),
            spot.rounds
        );
        let conditions = if spot.work == super::spots::Work::Timed {
            format!("{conditions}  ·  30 s each")
        } else {
            conditions
        };
        let count = self.rows.iter().filter(|r| r.stop == Stop::Target).count();
        let score = if self.error.is_some() {
            "Comparison interrupted".to_owned()
        } else if self.job.is_some() {
            format!("{} of 9 complete", self.rows.len())
        } else if self.rows.iter().all(|row| row.stop == Stop::Terminal) {
            "No betting".to_owned()
        } else {
            format!("{count} of {} met goal", self.rows.len())
        };
        heading(ui, r.min + vec2(0., 13.), "Compare methods", 22., TEXT);
        right(
            ui,
            pos2(r.right(), r.top() + 13.),
            &score,
            14.,
            if self.error.is_some() { CORAL } else { MINT },
        );
        label(ui, r.min + vec2(0., 42.), &conditions, 14., MUTED);
        announce(ui, r.with_max_y(r.top() + 55.), || {
            format!("Compare methods. {conditions}. {score}.")
        });
        let columns = [0.02, 0.24, 0.59, 0.795, 0.98].map(|t| r.left() + t * r.width());
        let draw = |y: f32, values: [&str; 5], colors: [Color32; 5]| {
            for (i, (value, color)) in values.into_iter().zip(colors).enumerate() {
                let at = pos2(columns[i], y);
                match i {
                    0 => heading(ui, at, value, 14., color),
                    1 => label(ui, at, value, 14., color),
                    _ => right(ui, at, value, 14., color),
                }
            }
        };
        draw(
            r.top() + 78.,
            ["Method", "Result", "Rounds", scores, "Time"],
            [MUTED; 5],
        );
        let y = r.top() + 95.;
        let stride = (r.bottom() - y) / 9.;
        for (i, method) in RULES.into_iter().enumerate() {
            let tile = rect(r.left(), y + i as f32 * stride, r.width(), stride - 4.);
            let name = schedule_name(method.schedule());
            let selected = method == self.training.method;
            let b = hit(ui, tile, ("Omaha rule", i));
            let color = if selected {
                rgb(24, 57, 61)
            } else if b.hovered() {
                LINE
            } else {
                WELL
            };
            ui.painter().rect_filled(tile, 8, color);
            if selected {
                ui.painter().rect_filled(
                    rect(tile.left(), tile.top() + 8., 3., tile.height() - 16.),
                    2,
                    MINT,
                );
            }
            if b.has_focus() {
                outline(ui, tile, 8, TEXT);
            }
            let (state, color) = if let Some(row) = self.rows.get(i) {
                row.status()
            } else if self.job.is_none() {
                ("Skipped", MUTED)
            } else if i == self.rows.len() {
                ("Running", BLUE)
            } else {
                ("Waiting", MUTED)
            };
            let mut detail = state.to_string();
            let mut fields = [String::new(), String::new(), String::new()];
            if let Some(row) = self.rows.get(i) {
                let gap = if self.prizes {
                    decimal(row.gap, 6)
                } else {
                    format!("{}%", decimal(row.gap, 6))
                };
                fields = [row.rounds.to_string(), gap, row.time()];
                detail = format!(
                    "{state}. {} rounds. {scores} {}. Training time {}.",
                    fields[0], fields[1], fields[2]
                );
            }
            draw(
                tile.center().y,
                [name, state, &fields[0], &fields[1], &fields[2]],
                [if selected { MINT } else { TEXT }, color, TEXT, TEXT, MUTED],
            );
            b.widget_info(|| WidgetInfo::selected(Role::RadioButton, b.enabled(), selected, name));
            ui.ctx().accesskit_node_builder(b.id, |n| {
                n.set_selected(selected);
                n.set_description(detail);
            });
            if b.clicked() {
                self.training.method = method;
                b.request_focus();
                ui.ctx().request_discard("Inspect Omaha method");
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, spot: &Spot) -> Action {
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            if self.stopping {
                return Action::Back;
            }
            self.error = done.err();
        }
        self.rows.extend(self.rx.try_iter());
        let pos = || {
            RULES
                .iter()
                .position(|&m| m == self.training.method)
                .unwrap()
        };
        let mut i = pos();
        if shortcut(ui, Key::ArrowDown) {
            i = (i + 1) % RULES.len();
        }
        if shortcut(ui, Key::ArrowUp) {
            i = (i + RULES.len() - 1) % RULES.len();
        }
        if i != pos() {
            self.training.method = RULES[i];
            ui.memory_mut(|m| {
                // The arrow already moved the selected row. Suppress egui's
                // second move when it resolves positional focus this frame.
                m.move_focus(FocusDirection::None);
                m.request_focus(ui.make_persistent_id(("Omaha rule", i)));
            });
        }
        let left = body.with_max_x(body.left() + body.width() * 0.56);
        let right_side = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_side);
        self.table(ui, left.shrink(16.), spot);
        let r = right_side.shrink(18.);
        let at = |y| r.min + vec2(0., y);
        let name = schedule_name(self.training.method.schedule());
        let help = hint(self.training.method);
        heading(ui, at(13.), name, 23., MINT);
        paragraph(
            ui,
            r.with_min_y(at(48.).y).with_max_y(at(110.).y),
            help,
            TEXT,
        );
        readout(ui, r.with_max_y(at(110.).y), "Omaha method note", || {
            format!("{name}. {help}")
        });
        let row = RULES
            .iter()
            .position(|&m| m == self.training.method)
            .and_then(|i| self.rows.get(i));
        if let Some(row) = row {
            let unit = if self.prizes { "prizes" } else { "chips" };
            let [a, b] = row
                .gains
                .map(|v| decimal(v, if self.prizes { 8 } else { 6 }));
            let gains = format!("OOP   {a}      ·      IP   {b}");
            let title = format!("Possible gains in {unit}");
            right(ui, pos2(r.right(), at(8.).y), &title, 13., MUTED);
            right(ui, pos2(r.right(), at(29.).y), &gains, 14., BLUE);
            let info = "Each player could gain this much by switching to their best response while the other strategy stays fixed. Smaller gains mean a closer solution.";
            let area = r.with_max_y(at(40.).y);
            readout(ui, area, "Possible gains", || {
                format!("{title}. {gains}. {info}")
            });
            ui.interact(
                area,
                ui.make_persistent_id("Omaha gain tip"),
                Sense::hover(),
            )
            .on_hover_text(info);
            let hand_area = r.with_min_y(at(112.).y).with_max_y(r.bottom() - 122.);
            if let (Some(hand), Some(current)) = (&self.hand, &row.profile) {
                hand.show(ui, hand_area, name, spot.training, current);
            } else {
                paragraph(ui, hand_area, info, TEXT);
                let msg = "Compare from a betting decision to see action frequencies and values for your selected hand.";
                let area = hand_area.with_min_y(at(214.).y);
                paragraph(ui, area, msg, MUTED);
                readout(ui, area, "Compare from decision", || msg.to_owned());
            }
        }
        let close = self
            .hand
            .as_ref()
            .zip(row.and_then(|row| row.profile.as_ref()))
            .is_some_and(|(hand, other)| hand.close_mix(other, spot.game.pot));
        let note = if let Some(error) = &self.error {
            error.as_str()
        } else if self.job.is_some() {
            "Each method starts with the same game. Pick a row to inspect it as the others finish."
        } else if row.is_some_and(|r| matches!(r.stop, Stop::Iterations | Stop::Deadline)) {
            if spot.work == super::spots::Work::Timed {
                "Provisional result. Use method runs this choice again with the full 5 min training limit."
            } else {
                "Provisional result. This run missed the goal. Choose Use method to try again with the same limits."
            }
        } else if close {
            "Both actions are within 0.001% of the pot in each run. When the values are this close, the mix can shift with little change in return."
        } else {
            "Time includes training and accuracy checks. It can vary. Choose Use method to solve again and reopen your hand."
        };
        let area = r.with_min_y(r.bottom() - 111.).with_max_y(r.bottom() - 54.);
        paragraph(
            ui,
            area,
            note,
            if self.error.is_some() { CORAL } else { MUTED },
        );
        readout(ui, area, "Omaha comparison guide", || note.to_owned());
        let w = (r.width() - 12.) * 0.5;
        let back = rect(r.left(), r.bottom() - 41., w, 41.);
        if let Some(job) = &self.job {
            ui.ctx().request_repaint_after(Duration::from_millis(80));
            if self.stopping {
                label(ui, back.left_center(), "Stopping…", 15., GOLD);
            } else if button(ui, back, "Stop comparison", None) || shortcut(ui, Key::Escape) {
                job.cancel.store(true, Ordering::Relaxed);
                self.stopping = true;
            }
        } else {
            if button(ui, back, "Back to hand", None) || shortcut(ui, Key::Escape) {
                return Action::Back;
            }
            if row.is_some()
                && button(
                    ui,
                    back.translate(vec2(w + 12., 0.)),
                    "Use method",
                    Some(MINT),
                )
            {
                return Action::Use(self.training);
            }
        }
        Action::Stay
    }
}
