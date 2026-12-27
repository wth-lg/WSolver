mod spots;
mod view;

use super::{Job, report::cards};
use crate::desktop::paint::*;
use eframe::egui::*;
use spots::{Spot, TARGET};
use std::sync::atomic::Ordering;
use wsolver::{
    equity::omaha::{
        parse_hand,
        postflop::{Stop, navigation::Explorer},
    },
    pot_limit::Street,
};

pub(super) struct Panel {
    spot: Spot,
    job: Option<Job<Explorer>>,
    state: State,
    view: view::View,
}

enum State {
    Start,
    Running,
    Stopped,
    Failed(String),
    Ready(Box<Explorer>),
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            spot: Spot::new(Street::Turn),
            state: State::Start,
            job: None,
            view: Default::default(),
        }
    }
}

impl Panel {
    fn request(&mut self, street: Street) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.spot = Spot::new(street);
        self.state = State::Start;
        self.view = view::View::default();
    }

    fn poll(&mut self, ui: &Ui) {
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            // A new selection or cancellation supersedes even a queued answer.
            if matches!(self.state, State::Running) {
                self.state = match result {
                    Ok(x) => State::Ready(Box::new(x)),
                    Err(e) => State::Failed(e),
                };
            }
        }
        if matches!(self.state, State::Start) && self.job.is_none() {
            let spot = self.spot.clone();
            self.state = match Job::spawn(ui.ctx().clone(), move |cancel| spot.solve(cancel)) {
                Ok(job) => {
                    self.job = Some(job);
                    State::Running
                }
                Err(e) => State::Failed(e),
            };
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("Omaha explorer").max_rect(body));
        let menu = body.with_max_x(body.left() + (body.width() * 0.315).clamp(308., 390.));
        let desk = body.with_min_x(menu.right() + gap);
        panel(ui, menu);
        let r = menu.shrink(16.);
        heading(ui, r.min + vec2(0., 11.), "Omaha high", 20., TEXT);
        right(
            ui,
            r.right_top() + vec2(0., 11.),
            "Heads-up  ·  No rake",
            13.,
            MUTED,
        );
        let w = (r.width() - 12.) / 3.;
        for (i, street) in [Street::Flop, Street::Turn, Street::River]
            .into_iter()
            .enumerate()
        {
            let active = street == self.spot.game.start;
            let row = rect(r.left() + i as f32 * (w + 6.), r.top() + 36., w, 34.);
            if button(ui, row, &format!("{street:?}"), active.then_some(BLUE)) && !active {
                self.request(street);
                ui.ctx().request_discard("Change Omaha example");
            }
        }
        self.poll(ui);
        self.setup(ui, r);
        if let State::Ready(game) = &self.state {
            self.view.show(ui, desk, gap, game);
            return;
        }
        panel(ui, desk);
        let p = desk.min + vec2(28., 42.);
        let (title, detail) = match &self.state {
            State::Failed(e) => ("Could not solve this spot", e.as_str()),
            State::Stopped => (
                "Solve stopped",
                "Run this example again or choose a different street.",
            ),
            _ => (
                "Solving on this Mac…",
                "Checking legal hands and all remaining boards. You can switch tools.",
            ),
        };
        heading(ui, p, title, 22., TEXT);
        paragraph(
            ui,
            Rect::from_min_size(p + vec2(0., 26.), vec2(desk.width() - 56., 80.)),
            detail,
            MUTED,
        );
        let action = rect(p.x, p.y + 108., 128., 38.);
        if let Some(job) = &self.job {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
            if !matches!(self.state, State::Stopped) && button(ui, action, "Cancel", Some(GOLD)) {
                job.cancel.store(true, Ordering::Relaxed);
                self.state = State::Stopped;
            }
        } else if button(ui, action, "Solve again", Some(MINT)) {
            self.request(self.spot.game.start);
            ui.ctx().request_discard("Retry Omaha");
        }
    }

    fn setup(&self, ui: &Ui, r: Rect) {
        let x = r.left();
        let extra = (r.height() - 520.).clamp(0., 160.);
        let p = |y: f32| pos2(x, r.top() + y);
        let s = &self.spot;
        heading(ui, p(97.), s.title, 19., MINT);
        paragraph(
            ui,
            Rect::from_min_size(p(116.), vec2(r.width(), 68.)),
            s.lesson,
            TEXT,
        );
        let top = 184. + extra * 0.15;
        let [a, b] = s.game.stacks;
        heading(ui, p(top), "Start  ·  Stacks & hands", 15., TEXT);
        right(
            ui,
            p(top) + vec2(r.width(), 0.),
            format!("Pot {} chips", s.game.pot),
            14.,
            GOLD,
        );
        let w = ((r.width() - 104.) / 8.).min(31.);
        for (i, (seat, stack)) in [("OOP", a), ("IP", b)].into_iter().enumerate() {
            let at = p(top + 18. + i as f32 * (w * 1.36 + 13.));
            heading(ui, at + vec2(0., 7.), seat, 14., TEXT);
            label(ui, at + vec2(0., 25.), stack, 13., MUTED);
            for (j, h) in s.hands[i].split(',').enumerate() {
                let at = at + vec2(44. + j as f32 * (4. * w + 34.), 0.);
                cards(ui, at, w, &parse_hand(h).unwrap(), &[]);
            }
        }
        let rules = top + 2. * (w * 1.36 + 13.) + 32. + extra * 0.1;
        heading(ui, p(rules), "Pot limit  ·  Preset sizes only", 15., TEXT);
        paragraph(
            ui,
            Rect::from_min_size(p(rules + 14.), vec2(r.width(), 68.)),
            s.sizes,
            MUTED,
        );
        label(
            ui,
            pos2(x, r.bottom() - 126.),
            "Use exactly 2 hole cards + 3 board cards.",
            14.,
            TEXT,
        );
        let y = r.bottom() - 104.;
        ui.painter().hline(r.x_range(), y, Stroke::new(1., LINE));
        if let State::Ready(xp) = &self.state {
            let z = xp.solution();
            let (status, col) = match z.stopped {
                Stop::Target => ("Target met", MINT),
                Stop::Iterations => ("Provisional · round limit", GOLD),
                Stop::Deadline => ("Provisional · time limit", GOLD),
                Stop::Terminal => ("No betting", TEXT),
            };
            heading(ui, pos2(x, y + 21.), status, 14., col);
            right(
                ui,
                pos2(r.right(), y + 21.),
                format!("{} rounds", z.iterations),
                13.,
                MUTED,
            );
            label(
                ui,
                pos2(x, y + 45.),
                format!(
                    "Gap {:.4}% of starting pot  ·  Goal {TARGET}%",
                    z.report.gap_pct
                ),
                14.,
                TEXT,
            );
            paragraph(
                ui,
                r.with_min_y(y + 60.),
                "Gap is the average gain from switching to a best reply in this game.",
                MUTED,
            );
        } else {
            label(
                ui,
                pos2(x, y + 25.),
                format!("Up to {} rounds  ·  2 workers", s.rounds),
                14.,
                TEXT,
            );
            label(
                ui,
                pos2(x, y + 52.),
                format!("Target gap {TARGET}% of pot"),
                14.,
                MUTED,
            );
        }
    }
}
