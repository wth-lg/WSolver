mod game;
mod lesson;
mod report;
mod turn;
mod worker;

use crate::desktop::{fields, paint::*};
use chop_solver::cards::parse_board;
use eframe::egui::*;
use game::{Draft, Game};
use report::Report;
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct Three {
    lesson: lesson::Lesson,
    turn: Option<turn::Turn>,
    draft: Draft,
    screen: Screen,
    job: Option<Receiver<Result<Game, String>>>,
}

#[derive(Default)]
enum Screen {
    #[default]
    First,
    Edited,
    Running,
    Error(String),
    Ready(Box<Report>),
}

impl Draft {
    fn edit(&mut self, ui: &mut Ui, r: Rect, training: bool) -> Result<bool, String> {
        if !training
            && button(
                ui,
                rect(r.right() - 92., r.top(), 92., 29.),
                "Example",
                None,
            )
        {
            *self = Self::default();
            ui.ctx().request_discard("Restore three-player example");
            return Ok(true);
        }
        let mut changed = false;
        let mut error = None;
        let mut field = |area: Rect, name: &str, value: &mut String, range: bool| {
            label(ui, area.min - vec2(0., 12.), name, 13., MUTED);
            changed |= fields::input(ui, area, name, value, range);
            let limit = if range { fields::INLINE_BYTES } else { 48 };
            if value.len() > limit {
                *value = String::new();
                error = Some(format!("{name} was cleared. Use at most {limit} bytes."));
                ui.ctx().request_discard("Reject oversized input");
            }
        };
        let x = r.left();
        let extra = (r.height() - 524.).clamp(0., 156.) / 10.;
        let stack = (r.width() * 0.32).max(84.);
        let mut y = r.top() + 53.;
        field(
            rect(x, y, r.width() - stack - 10., 30.),
            if training {
                "Turn  ·  4 cards"
            } else {
                "Board  ·  4 or 5 cards"
            },
            &mut self.board,
            false,
        );
        field(
            rect(r.right() - stack, y, stack, 30.),
            "Start pot (bb)",
            &mut self.pot,
            false,
        );
        y += 52. + extra;
        for i in 0..3 {
            let seat = i + 1;
            let h = 42. + extra;
            field(
                rect(x, y, r.width() - stack - 10., h),
                &format!("Seat {seat} range"),
                &mut self.ranges[i],
                true,
            );
            field(
                rect(r.right() - stack, y, stack, h),
                &format!("S{seat} stack (bb)"),
                &mut self.stacks[i],
                false,
            );
            y += 64. + 2. * extra;
        }
        let half = (r.width() - 10.) / 2.;
        let turn = training || parse_board(&self.board).is_ok_and(|cards| cards.len() == 4);
        if turn {
            field(
                rect(x, y, half, 30.),
                "Turn bets (% pot)",
                &mut self.turn,
                false,
            );
        }
        field(
            rect(
                if turn { x + half + 10. } else { x },
                y,
                if turn { half } else { r.width() },
                30.,
            ),
            "River bets (% pot)",
            &mut self.river,
            false,
        );
        if training {
            return error.map_or(Ok(changed), Err);
        }
        for ((a, left), (b, right)) in [
            (
                ("Mean target (% pot)", &mut self.target),
                ("Max rounds", &mut self.rounds),
            ),
            (
                ("Threads", &mut self.threads),
                ("Time limit (s)", &mut self.seconds),
            ),
        ] {
            y += 52. + extra;
            field(rect(x, y, half, 30.), a, left, false);
            field(rect(x + half + 10., y, half, 30.), b, right, false);
        }
        label(
            ui,
            pos2(x, r.bottom() - 64.),
            "1 or 2 shared bet sizes  ·  e.g. 33, 75",
            13.,
            MUTED,
        );
        error.map_or(Ok(changed), Err)
    }
}

impl Three {
    fn start(&mut self, ctx: Context) {
        let draft = self.draft.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        match std::thread::Builder::new().spawn(move || {
            let _ = tx.send(draft.solve());
            ctx.request_repaint();
        }) {
            Ok(_) => {
                self.job = Some(rx);
                self.screen = Screen::Running;
            }
            Err(e) => self.screen = Screen::Error(e.to_string()),
        }
    }

    fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        let result = match job.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("The solver stopped unexpectedly.".into()),
            Ok(answer) => answer,
        };
        self.job = None;
        // Edits invalidate the answer but retain the slot until the job finishes.
        if matches!(self.screen, Screen::Running) {
            self.screen = match result {
                Ok(game) => Screen::Ready(Box::new(Report::new(game))),
                Err(e) => Screen::Error(e),
            };
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        self.poll();
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("three-way").max_rect(body));
        if self.lesson.show(ui, body, gap, self.job.is_none()) {
            return;
        }
        let form = body.with_max_x(body.left() + (body.width() * 0.286).clamp(286., 352.));
        if let Some(turn) = &mut self.turn {
            if turn.show(ui, body, form, gap) {
                self.turn = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(turn::TITLE)));
                ui.ctx().request_discard("Return to three-way");
            }
            return;
        }
        panel(ui, form);
        let inner = form.shrink(14.);
        if button(
            ui,
            rect(inner.left(), inner.top(), 148., 29.),
            lesson::TITLE,
            Some(MINT),
        ) && !lesson::repeating(ui)
        {
            self.lesson.open(ui);
            return;
        }
        match self.draft.edit(ui, inner, false) {
            Err(e) => self.screen = Screen::Error(e),
            Ok(true) => self.screen = Screen::Edited,
            Ok(false) => {}
        }
        let run = inner.with_min_y(inner.bottom() - 42.);
        if self.job.is_some() || self.lesson.busy() {
            let text = if matches!(self.screen, Screen::Running) {
                "Solving…"
            } else {
                "Finishing previous solve…"
            };
            ui.painter()
                .text(run.center(), Align2::CENTER_CENTER, text, bold(15.), MINT);
        } else if button(
            ui,
            run.with_min_x(run.right() - 109.),
            turn::TITLE,
            Some(BLUE),
        ) && !lesson::repeating(ui)
        {
            self.turn = Some(turn::Turn::new(self.draft.clone()));
            ui.ctx().request_discard("Open turn training");
            return;
        } else if matches!(self.screen, Screen::First)
            || button(
                ui,
                run.with_max_x(run.right() - 117.),
                "Solve three-way",
                Some(MINT),
            )
        {
            self.start(ui.ctx().clone());
            ui.ctx().request_discard("Start three-way solve");
        }

        let desk = body.with_min_x(form.right() + gap);
        let (title, hint, color) = match &mut self.screen {
            Screen::Ready(report) => return report.show(ui, desk, gap),
            Screen::Error(e) => ("Check your setup", e.as_str(), CORAL),
            Screen::Edited => (
                "Ready to study",
                "Solve to see how each player responds. Seat 1 acts first unless already all-in.",
                TEXT,
            ),
            _ => (
                "Solving three ranges…",
                "The time limit is checked between rounds. Measuring gains and preparing results can take longer.",
                MINT,
            ),
        };
        panel(ui, desk);
        let r = desk.shrink(26.);
        heading(ui, r.min + vec2(0., 16.), title, 21., color);
        if let Ok(board) = parse_board(&self.draft.board)
            && (4..=5).contains(&board.len())
        {
            for (i, c) in board.into_iter().enumerate() {
                card(
                    ui,
                    rect(r.left() + i as f32 * 56., r.top() + 44., 50., 68.),
                    c,
                );
            }
        }
        paragraph(
            ui,
            r.with_min_y(r.top() + 132.).with_max_y(r.bottom() - 76.),
            hint,
            TEXT,
        );
        paragraph(
            ui,
            r.with_min_y(r.bottom() - 64.),
            "Enter four cards for the turn or five for the river. Each seat can win the starting pot. No prior side pots or tournament payouts. Bets near the effective stack go all-in. The tree budget is 128 MiB.",
            MUTED,
        );
    }
}
