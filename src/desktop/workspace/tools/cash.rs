mod form;
mod results;
mod solve;
mod study;

use crate::desktop::{fields, model::Setup, paint::*};
use chop_solver::cards::parse_board;
use eframe::egui::*;
use results::{Comparison, number};
use solve::{Draft, Job, Request};
use std::{
    sync::{atomic::Ordering, mpsc::TryRecvError},
    time::Duration,
};
use study::StudyDraft;
use wsolver::river::Schedule;

#[derive(Default)]
pub(super) struct Cash {
    draft: Draft,
    from_study: bool,
    compact: Box<StudyDraft>,
    job: Option<Job>,
    screen: Screen,
}

#[derive(Default)]
enum Screen {
    #[default]
    First,
    Edited,
    Running,
    Cancelled,
    Error(String),
    Ready(Box<Comparison>),
}

impl Draft {
    fn edit(&mut self, ui: &mut Ui, r: Rect) -> Result<bool, String> {
        let x = r.left();
        let w = r.width();
        let half = (w - 10.) / 2.;
        let extra = (r.height() - 524.).clamp(0., 156.) / 10.;
        heading(ui, r.min + vec2(0., 15.), "River setup", 18., TEXT);
        if button(
            ui,
            rect(r.right() - 98., r.top(), 98., 29.),
            "Example",
            None,
        ) {
            *self = Self::default();
            ui.ctx().request_discard("Restore cash example");
            return Ok(true);
        }
        let mut changed = false;
        let mut error = None;
        let mut field = |area: Rect, title: &str, value: &mut String, range| {
            label(ui, area.left_top() - vec2(0., 12.), title, 13., MUTED);
            changed |= fields::input(ui, area, title, value, range);
            let limit = if range { fields::INLINE_BYTES } else { 48 };
            if value.len() > limit {
                *value = String::new();
                error = Some(format!("{title} was cleared. Use at most {limit} bytes."));
                ui.ctx().request_discard("Reject oversized cash input");
            }
        };
        let mut y = r.top() + 53.;
        field(
            rect(x, y, w, 30.),
            "Board  ·  5 cards",
            &mut self.board,
            false,
        );
        y += 52. + extra;
        for (name, value) in [
            ("OOP range  ·  acts first", &mut self.oop),
            ("IP range  ·  acts second", &mut self.ip),
        ] {
            field(rect(x, y, w, 37. + extra), name, value, true);
            y += 59. + 2. * extra;
        }
        let [oop, ip] = &mut self.bets;
        for ((a, left), (b, right)) in [
            (
                ("Gross pot (bb)", &mut self.pot),
                ("Effective stack (bb)", &mut self.stack),
            ),
            (("OOP bets (% pot)", oop), ("IP bets (% pot)", ip)),
            (
                ("Rake (%)", &mut self.options.rate),
                ("Cap (bb) · optional", &mut self.options.cap),
            ),
            (
                ("Target (% pot)", &mut self.options.target),
                ("Max rounds", &mut self.options.rounds),
            ),
        ] {
            field(rect(x, y, half, 30.), a, left, false);
            field(rect(x + half + 10., y, half, 30.), b, right, false);
            y += 52. + extra;
        }
        label(
            ui,
            pos2(x, y - 7.),
            "Mean gain target  ·  15 s per run",
            13.,
            MUTED,
        );
        for (i, name) in ["Stock DCFR", "HS-15"].iter().enumerate() {
            let hs = i == 1;
            let active = matches!(self.schedule, Schedule::Hs15) == hs;
            let tile = rect(x + i as f32 * (half + 10.), r.bottom() - 86., half, 34.);
            if button(ui, tile, name, active.then_some(BLUE)) && !active {
                self.schedule = if hs { Schedule::Hs15 } else { Schedule::Stock };
                changed = true;
                ui.ctx().request_discard("Switch cash schedule");
            }
        }
        error.map_or(Ok(changed), Err)
    }

    fn preview(&self, ui: &Ui, r: Rect, rule: &str) {
        heading(ui, r.min + vec2(0., 11.), "River", 18., TEXT);
        right(ui, r.right_top() + vec2(0., 11.), "No raises", 14., MUTED);
        let w = ((r.width() - 20.) / 5.).min(44.);
        if let Ok(cards) = parse_board(&self.board)
            && cards.len() == 5
        {
            for (i, c) in cards.into_iter().enumerate() {
                card(
                    ui,
                    rect(r.left() + i as f32 * (w + 5.), r.top() + 33., w, w * 1.36),
                    c,
                );
            }
        } else {
            label(
                ui,
                r.min + vec2(0., 57.),
                "Enter five distinct cards",
                14.,
                GOLD,
            );
        }
        let y = r.top() + w * 1.36 + 54.;
        heading(ui, pos2(r.left(), y), rule, 14., GOLD);
        paragraph(
            ui,
            r.with_min_y(y + 16.),
            "Blank bets mean check only. Uncalled chips return before rake. Ties split the rest.",
            TEXT,
        );
    }
}

impl Cash {
    pub fn modes(&mut self, ui: &Ui, area: Rect) {
        for (study, name, x) in [(false, "Quick river", 0.), (true, "From Study", 110.)] {
            let active = self.from_study == study;
            if button(
                ui,
                rect(area.left() + x, area.top(), 102., area.height()),
                name,
                active.then_some(MINT),
            ) && !active
            {
                self.from_study = study;
                self.invalidate(Ok(true));
                ui.ctx().request_discard("Switch cash game");
            }
        }
    }

    fn invalidate(&mut self, edit: Result<bool, String>) {
        if edit != Ok(false) {
            if let Some(job) = &self.job {
                job.cancel.store(true, Ordering::Relaxed);
            }
            self.screen = edit.err().map_or(Screen::Edited, Screen::Error);
        }
    }

    fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        let result = match job.reply.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("The worker stopped. Check the inputs and try again.".into())
            }
        };
        if !job.cancel.load(Ordering::Relaxed) {
            self.screen = match result {
                Ok(pair) => Screen::Ready(Box::new(pair)),
                Err(e) => Screen::Error(e),
            };
        }
        self.job = None;
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, study: &Setup) {
        self.poll();
        let ui = &mut ui.new_child(
            UiBuilder::new()
                .id_salt(("cash", self.from_study))
                .max_rect(body),
        );
        let setup = body.with_max_x(body.left() + (body.width() * 0.285).clamp(284., 352.));
        panel(ui, setup);
        let form = setup.shrink(14.);
        let edit = if self.from_study {
            self.compact.edit(ui, form, study)
        } else {
            self.draft.edit(ui, form)
        };
        self.invalidate(edit);
        let run = form.with_min_y(form.bottom() - 42.);
        if let Some(job) = &self.job {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
            if job.cancel.load(Ordering::Relaxed) {
                heading(ui, run.left_center(), "Stopping…", 15., GOLD);
            } else if button(ui, run, "Cancel", Some(GOLD)) {
                job.cancel.store(true, Ordering::Relaxed);
                self.screen = Screen::Cancelled;
            }
        } else if matches!(self.screen, Screen::First) || button(ui, run, "Compare", Some(MINT)) {
            let request = if self.from_study {
                Request::Study(self.compact.clone())
            } else {
                Request::Quick(Box::new(self.draft.clone()))
            };
            match Job::start(ui.ctx().clone(), request) {
                Ok(job) => {
                    self.job = Some(job);
                    self.screen = Screen::Running;
                }
                Err(e) => self.screen = Screen::Error(e),
            }
            ui.ctx().request_repaint();
        }
        let rest = body.with_min_x(setup.right() + gap);
        let top = rest.with_max_y(rest.top() + (rest.height() * 0.39).clamp(218., 260.));
        let board = top.with_max_x(top.left() + (rest.width() * 0.34).min(295.));
        let summary = top.with_min_x(board.right() + gap);
        let detail = rest.with_min_y(top.bottom() + gap);
        for r in [board, summary, detail] {
            panel(ui, r);
        }
        let rule = match &self.screen {
            Screen::Ready(pair) if pair.rule.len() <= 27 => pair.rule.as_str(),
            _ => "How rake works",
        };
        if self.from_study {
            self.compact.preview(ui, board.shrink(14.), &self.screen);
        } else {
            self.draft.preview(ui, board.shrink(14.), rule);
        }
        let summary = summary.shrink(14.);
        let detail = detail.shrink(14.);
        let (title, message, color) = match &mut self.screen {
            Screen::Ready(pair) => return pair.show(ui, summary, detail),
            Screen::Error(error) if error.len() > 160 => (
                "Check the ranges",
                "Try comma-separated hands like QQ,AKs:0.5.".into(),
                CORAL,
            ),
            Screen::Error(error) => ("Check the inputs", error.clone(), CORAL),
            Screen::Running => {
                let latest = self
                    .job
                    .as_ref()
                    .and_then(|job| *job.latest.lock().unwrap());
                let progress = latest.map_or_else(
                    || "Preparing the game…".into(),
                    |(phase, p)| {
                        format!(
                            "{phase}  ·  Round {}  ·  {}% mean gain\nCheckpoint at {:.1} s in this run",
                            p.iterations,
                            number(p.mean_gain_pct),
                            p.seconds
                        )
                    },
                );
                ("Comparing strategies", progress, GOLD)
            }
            Screen::Cancelled => (
                "Comparison cancelled",
                "Compare again to start from a fresh strategy.".into(),
                GOLD,
            ),
            _ if self.from_study => (
                "Compare the same spot",
                "Run two fresh Compact solves. Both players can adapt to the fee. Compare each seat’s expected value (EV) and what it could gain by changing its own strategy alone.\n\nThe target uses their mean gain as a percentage of the gross starting pot. Variable rake can prevent convergence.".into(),
                MINT,
            ),
            _ => (
                "Inputs changed",
                "Compare to solve this river with and without the fee.".into(),
                MINT,
            ),
        };
        heading(ui, summary.min + vec2(0., 18.), title, 20., color);
        paragraph(ui, summary.with_min_y(summary.top() + 50.), message, TEXT);
        if self.from_study {
            return self.compact.guide(ui, detail);
        }
        let tips = [
            (
                "Set the river",
                "Use * for all hands or QQ:0.5 for half weight. Enter up to two opening bets per seat, like 50,100. Leave a bet field blank to check only.",
            ),
            (
                "Compare the same hand",
                "Both runs start fresh. Choose a decision and a hand to see how its action frequencies and values change.",
            ),
            (
                "Read the target",
                "Mean gain averages what each seat could gain by changing its strategy alone. Variable rake makes this a general-sum game. Convergence is not guaranteed.",
            ),
        ];
        for (i, (name, help)) in tips.into_iter().enumerate() {
            let y = detail.top() + i as f32 * detail.height() / 3.;
            heading(ui, pos2(detail.left(), y + 13.), name, 16., MINT);
            paragraph(ui, detail.with_min_y(y + 32.), help, TEXT);
        }
    }
}
