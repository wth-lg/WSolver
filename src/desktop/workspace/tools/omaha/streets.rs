mod draft;
mod editor;
mod spots;
mod training;
mod view;

use super::{Job, report::cards};
use crate::desktop::paint::*;
use draft::{Draft, STREETS};
use editor::Command;
use eframe::egui::*;
use spots::Spot;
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
    solved: Option<Box<(Spot, Explorer)>>,
    editor: Option<Box<Draft>>,
    error: Option<String>,
    view: view::View,
    start_page: usize,
}

enum State {
    Start,
    Running,
    Stopped,
    Idle,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            spot: Spot::new(Street::Turn),
            state: State::Start,
            solved: None,
            editor: None,
            error: None,
            job: None,
            view: Default::default(),
            start_page: 0,
        }
    }
}

impl Panel {
    fn request(&mut self, spot: Spot) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.spot = spot;
        self.error = None;
        self.state = State::Start;
    }

    fn cancel(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.editor = None;
        self.error = None;
        if let Some(game) = &self.solved {
            self.spot = game.0.clone();
            self.state = State::Idle;
        } else {
            self.state = State::Stopped;
        }
    }

    fn poll(&mut self, ui: &Ui) {
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            // A new selection or cancellation supersedes even a queued answer.
            if matches!(self.state, State::Running) {
                self.state = State::Idle;
                match result {
                    Ok(x) => {
                        self.editor = None;
                        self.view = Default::default();
                        self.start_page = 0;
                        self.solved = Some(Box::new((self.spot.clone(), x)));
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if matches!(self.state, State::Start) && self.job.is_none() {
            let spot = self.spot.clone();
            self.state = match Job::spawn(ui.ctx().clone(), move |cancel| spot.solve(cancel)) {
                Ok(job) => {
                    self.job = Some(job);
                    State::Running
                }
                Err(e) => {
                    self.error = Some(e);
                    State::Idle
                }
            };
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("Omaha explorer").max_rect(body));
        self.poll(ui);
        if self.job.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(draft) = &mut self.editor {
            match draft.edit(ui, body, gap, self.job.is_some(), &mut self.error) {
                Command::Solve(spot) => self.request(*spot),
                Command::Back => self.cancel(),
                Command::Stay => return,
            }
            ui.ctx().request_discard("Edit Omaha game");
            return;
        }
        let ready = matches!(self.state, State::Idle) && self.error.is_none();
        let menu = body.with_max_x(body.left() + (body.width() * 0.315).clamp(308., 390.));
        let desk = body.with_min_x(menu.right() + gap);
        panel(ui, menu);
        let r = menu.shrink(16.);
        heading(ui, r.min + vec2(0., 11.), "Omaha high", 20., TEXT);
        if ready
            && button(
                ui,
                rect(r.right() - 100., r.top() - 4., 100., 31.),
                "Edit game",
                Some(MINT),
            )
        {
            self.editor = Some(Box::new(Draft::from(&self.spot)));
            ui.ctx().request_discard("Open Omaha editor");
            return;
        }
        let w = (r.width() - 12.) / 3.;
        for (i, street) in STREETS.into_iter().enumerate() {
            let active = !self.spot.custom && street == self.spot.game.start;
            let title = if self.spot.custom {
                format!("{street:?} demo")
            } else {
                format!("{street:?}")
            };
            let row = rect(r.left() + i as f32 * (w + 6.), r.top() + 36., w, 34.);
            if button(ui, row, &title, active.then_some(BLUE)) && !active {
                self.request(Spot::new(street));
                ui.ctx().request_discard("Change Omaha example");
                return;
            }
        }
        if let Some((source, game)) = self.solved.as_deref().filter(|_| ready) {
            Self::setup(ui, r, source, Some(game), &mut self.start_page);
            self.view.show(ui, desk, gap, game);
            return;
        }
        Self::setup(ui, r, &self.spot, None, &mut self.start_page);
        panel(ui, desk);
        let p = desk.min + vec2(28., 42.);
        let (title, detail) = match (&self.state, &self.error) {
            (_, Some(e)) => ("Could not solve this spot", e.as_str()),
            (State::Stopped, _) => (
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
        if self.job.is_some() {
            if !matches!(self.state, State::Stopped) && button(ui, action, "Cancel", Some(GOLD)) {
                self.cancel();
                ui.ctx().request_discard("Stop Omaha solve");
            }
        } else if button(ui, action, "Solve again", Some(MINT)) {
            self.request(self.spot.clone());
            ui.ctx().request_discard("Retry Omaha");
        }
    }

    fn setup(ui: &Ui, r: Rect, s: &Spot, game: Option<&Explorer>, page: &mut usize) {
        let x = r.left();
        let extra = (r.height() - 520.).clamp(0., 160.);
        let p = |y: f32| pos2(x, r.top() + y);
        heading(ui, p(97.), s.title, 19., MINT);
        paragraph(
            ui,
            Rect::from_min_size(p(116.), vec2(r.width(), 68.)),
            &s.lesson,
            TEXT,
        );
        right(ui, p(97.) + vec2(r.width(), 0.), "No rake", 13., MUTED);
        if s.custom {
            label(
                ui,
                p(141.),
                format!("Max rounds {}  ·  Workers {}", s.rounds, s.threads),
                14.,
                MUTED,
            );
        }
        let top = if s.custom { 166. } else { 184. } + extra * 0.15;
        let [a, b] = s.game.stacks;
        let pages = s
            .blocked
            .iter()
            .map(|seat| seat.len().div_ceil(2))
            .max()
            .unwrap();
        let first = if pages > 1 {
            let y = p(top).y;
            if *page == 0 {
                heading(ui, pos2(x, y), "Inputs", 14., TEXT);
            } else if button(ui, rect(x, y - 13., 48., 26.), "Prev", None) {
                *page -= 1;
            }
            if *page + 1 < pages && button(ui, rect(x + 108., y - 13., 48., 26.), "Next", None) {
                *page += 1;
            }
            label(
                ui,
                pos2(x + 56., y),
                format!("{}/{}", *page + 1, pages),
                14.,
                TEXT,
            );
            2 * *page
        } else {
            heading(ui, p(top), "Start  ·  Stacks & hands", 15., TEXT);
            0
        };
        right(
            ui,
            p(top) + vec2(r.width(), 0.),
            format!("Pot {} chips", s.game.pot),
            14.,
            GOLD,
        );
        let w = ((r.width() - 104.) / 8.).min(if s.custom { 24. } else { 31. });
        let stride = w * 1.36 + if s.custom { 25. } else { 13. };
        for (i, (seat, stack)) in [("OOP", a), ("IP", b)].into_iter().enumerate() {
            let at = p(top + 18. + i as f32 * stride);
            heading(ui, at + vec2(0., 7.), seat, 14., TEXT);
            label(ui, at + vec2(0., 25.), stack, 13., MUTED);
            let entries = s.hands[i].split(',').skip(first).take(2);
            if entries.clone().next().is_none() {
                label(ui, at + vec2(44., 16.), "No more hands", 13., MUTED);
            }
            for (j, h) in entries.enumerate() {
                let at = at + vec2(44. + j as f32 * (4. * w + 34.), 0.);
                let (name, weight) = h.split_once(':').unwrap_or((h, "1"));
                let hand = parse_hand(name.trim()).expect("validated holding");
                cards(ui, at, w, &hand, &[]);
                if s.custom {
                    let point = at + vec2(0., w * 1.36 + 10.);
                    if s.blocked[i][first + j] {
                        label(ui, point, "Blocked", 12., GOLD);
                    } else {
                        label(ui, point, format!("Weight {}", weight.trim()), 12., MUTED);
                    }
                }
            }
        }
        let rules = top + 2. * stride + 32. + extra * 0.1;
        heading(
            ui,
            p(rules),
            if s.custom {
                "Pot limit  ·  OOP / IP opens"
            } else {
                "Pot limit  ·  Preset sizes only"
            },
            15.,
            TEXT,
        );
        paragraph(
            ui,
            Rect::from_min_size(p(rules + 14.), vec2(r.width(), 68.)),
            &s.sizes,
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
        heading(ui, pos2(x, y + 17.), s.training.summary(), 14., TEXT);
        if let Some(xp) = game {
            let z = xp.solution();
            let (status, col) = match z.stopped {
                Stop::Target => ("Target met", MINT),
                Stop::Iterations => ("Provisional · round limit", GOLD),
                Stop::Deadline => ("Provisional · time limit", GOLD),
                Stop::Terminal => ("No betting", TEXT),
            };
            heading(ui, pos2(x, y + 41.), status, 14., col);
            right(
                ui,
                pos2(r.right(), y + 41.),
                format!("{} rounds", z.iterations),
                13.,
                MUTED,
            );
            label(
                ui,
                pos2(x, y + 65.),
                format!("Gap {:.4}% of pot  ·  Goal {}%", z.report.gap_pct, s.target),
                14.,
                TEXT,
            );
            label(
                ui,
                pos2(x, y + 89.),
                "Gap = mean best-reply gain / starting pot",
                13.,
                MUTED,
            );
        } else {
            label(
                ui,
                pos2(x, y + 45.),
                format!("Up to {} rounds  ·  Workers {}", s.rounds, s.threads),
                14.,
                TEXT,
            );
            label(
                ui,
                pos2(x, y + 72.),
                format!("Target gap {}% of pot", s.target),
                14.,
                MUTED,
            );
        }
    }
}
