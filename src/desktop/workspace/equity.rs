//! Equity owns its draft. Study is only read on entry or an explicit copy.
mod report;

use super::super::{
    editor::Editor,
    fields::{INLINE_BYTES, input, range_editor},
    model::Setup,
    paint::*,
    range::Seat,
};
use eframe::egui::*;
use report::Report;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use wsolver::equity::{self, Options, omaha};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Mode {
    Postflop,
    Preflop,
    Omaha,
}

pub struct Calculator {
    drafts: [Setup; 3],
    mode: Mode,
    editor: Option<(Editor, Setup)>,
    result: Option<Result<Report, String>>,
    job: Option<Receiver<Result<Report, String>>>,
    requested: bool,
    edited: bool,
}

fn example(mode: Mode) -> Setup {
    let (board, oop, ip) = match mode {
        Mode::Preflop => ("", "AsAh", "KdKc"),
        Mode::Omaha => (
            "Ah 7h 2c",
            "KhQhJcTc:0.5,AdAs9d8d,AhJsKsQd",
            "Ac7d6s5s,KhTh9s8s:0.5,Ad7s6d5d:0.25",
        ),
        Mode::Postflop => (
            "2c 3d 4h 5s",
            "AsAd,6c6d:0.5,2c2d",
            "AsAd,AcAh:0.25,6cKh:0.5",
        ),
    };
    Setup {
        board: board.into(),
        oop: oop.into(),
        ip: ip.into(),
        ..Setup::default()
    }
}

impl Calculator {
    pub fn new(study: &Setup) -> Self {
        Self {
            drafts: [study.clone(), example(Mode::Preflop), example(Mode::Omaha)],
            mode: Mode::Postflop,
            editor: None,
            result: None,
            job: None,
            requested: true,
            edited: false,
        }
    }

    pub fn copy_study(&mut self, study: &Setup) {
        self.mode = Mode::Postflop;
        self.drafts[self.mode as usize].clone_from(study);
        self.invalidate(true);
    }

    fn invalidate(&mut self, run: bool) {
        self.result = None;
        self.edited = true;
        self.requested = run;
    }

    // Only one calculation runs at a time. Edits retire it immediately, even
    // if a later edit restores the old text, and a new request waits its turn.
    fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.job {
            let value = match rx.try_recv() {
                Ok(report) => report,
                Err(TryRecvError::Disconnected) => {
                    Err("Calculation stopped. Try smaller ranges.".into())
                }
                Err(TryRecvError::Empty) => return,
            };
            self.job = None;
            if !self.edited {
                self.result = Some(value);
            }
        }
        if std::mem::take(&mut self.requested) {
            let mode = self.mode;
            let setup = &self.drafts[mode as usize];
            if setup.board.len() + setup.oop.len() + setup.ip.len() > wsolver::MAX_INPUT_BYTES {
                self.result = Some(Err(
                    "Equity input exceeds 1 MiB. Shorten the inputs and try again.".into(),
                ));
                return;
            }
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            let board = setup.board.clone();
            let oop = setup.oop.clone();
            let ip = setup.ip.clone();
            self.job = Some(rx);
            self.edited = false;
            thread::spawn(move || {
                let options = Options::default();
                let ranges = [oop.as_str(), ip.as_str()];
                let result = match mode {
                    Mode::Preflop => {
                        equity::preflop::calculate(ranges, options.threads).map(Report::preflop)
                    }
                    Mode::Postflop => {
                        equity::calculate(&board, ranges, options).and_then(Report::holdem)
                    }
                    Mode::Omaha => {
                        omaha::calculate(&board, ranges, options).and_then(Report::omaha)
                    }
                };
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let left = body.with_max_x(body.left() + (body.width() * 0.255).clamp(266., 332.));
        let main = body.with_min_x(left.right() + gap);
        if let Some((editor, draft)) = &mut self.editor
            && editor.show(ui.ctx(), draft)
        {
            let setup = &mut self.drafts[self.mode as usize];
            if *draft != *setup {
                std::mem::swap(draft, setup);
                self.invalidate(false);
            }
            self.editor = None;
        }
        panel(ui, left);
        ui.push_id(("equity setup", self.mode), |ui| {
            self.form(ui, left.shrink(16.))
        });
        self.poll(ui.ctx());
        if let Some(Ok(report)) = &mut self.result {
            report.show(ui, main, gap);
            return;
        }
        panel(ui, main);
        let limited = matches!(&self.result,Some(Err(msg)) if msg.starts_with("need ") && msg.contains("limit is"));
        let (title, note, color) = match &self.result {
            Some(Err(message)) if limited => ("Calculation limit reached", message.as_str(), GOLD),
            Some(Err(message)) => ("Check your inputs", message.as_str(), CORAL),
            _ if self.requested => (
                "Waiting for the previous calculation",
                "Your latest inputs will run next.",
                MINT,
            ),
            _ if self.job.is_some() && !self.edited => (
                "Calculating equity…",
                if self.mode == Mode::Preflop {
                    "Looking up each legal matchup on this Mac."
                } else {
                    "Checking every legal board completion on this Mac."
                },
                MINT,
            ),
            _ => (
                "Ready to compare",
                "Choose Calculate equity to compare the two ranges at showdown. Each win earns the whole pot and each tie earns half.",
                TEXT,
            ),
        };
        let r = Rect::from_center_size(main.center(), vec2(450., 140.));
        heading(ui, r.min, title, 23., color);
        paragraph(
            ui,
            r.with_min_y(r.top() + 32.),
            note.chars().take(230).collect::<String>(),
            MUTED,
        );
        label(
            ui,
            r.left_bottom(),
            if limited {
                "Try fewer hands or add another board card."
            } else if self.mode == Mode::Preflop {
                "Two hands can only meet if they share no cards."
            } else {
                "Hands that overlap the board or every opponent are blocked."
            },
            15.,
            MUTED,
        );
    }

    fn form(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        heading(ui, pos2(x, y + 15.), "Equity setup", 20., TEXT);
        if button(ui, rect(r.right() - 84., y, 84., 30.), "Example", None) {
            self.drafts[self.mode as usize] = example(self.mode);
            self.invalidate(true);
        }
        for (i, (mode, name)) in [
            (Mode::Postflop, "Hold’em"),
            (Mode::Preflop, "Preflop"),
            (Mode::Omaha, "Omaha 4"),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.mode == mode;
            let step = (w + 6.) / 3.;
            if button(
                ui,
                rect(x + step * i as f32, y + 46., step - 6., 34.),
                name,
                active.then_some(MINT),
            ) && !active
            {
                self.mode = mode;
                self.invalidate(true);
            }
        }
        let start = if self.mode == Mode::Preflop {
            heading(
                ui,
                pos2(x, y + 110.),
                "Hold’em  ·  No board cards",
                16.,
                TEXT,
            );
            paragraph(
                ui,
                rect(x, y + 130., w, 62.),
                "All 1,712,304 boards count for each matchup. “Use Study” loads a postflop spot.",
                MUTED,
            );
            y + 215.
        } else {
            self.board(ui, r)
        };
        let step = (r.bottom() - start - 103.) / 2.;
        for (i, seat) in [Seat::First, Seat::Second].into_iter().enumerate() {
            let field = rect(x, start + step * i as f32, w, step - 35.);
            let setup = &mut self.drafts[self.mode as usize];
            let name = if self.mode == Mode::Preflop {
                ["First seat", "Second seat"][i]
            } else {
                seat.label()
            };
            label(ui, pos2(x, field.top() - 16.), name, 13., MUTED);
            if self.mode != Mode::Omaha
                && let Some(range) =
                    range_editor(ui, pos2(r.right(), field.top() - 16.), seat, setup)
            {
                self.editor = Some((range, setup.clone()));
            }
            if input(ui, field, name, seat.text(setup), true) {
                self.invalidate(false);
            }
        }
        let note = if self.mode == Mode::Omaha {
            "Enter four cards per hand, like AsKdQhJs:0.5. Separate hands with commas."
        } else {
            "Use AKs for matching suits, AKo for different suits or AA:0.5 for aces at half weight."
        };
        paragraph(ui, rect(x, r.bottom() - 121., w, 69.), note, MUTED);
        let action = rect(x, r.bottom() - 42., w, 42.);
        if self.requested || self.job.is_some() && !self.edited {
            ui.painter().text(
                action.center(),
                Align2::CENTER_CENTER,
                "Calculating…",
                bold(15.),
                MUTED,
            );
        } else if button(ui, action, "Calculate equity", Some(MINT)) {
            self.invalidate(true);
        }
    }

    fn board(&mut self, ui: &mut Ui, r: Rect) -> f32 {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let small = r.height() < 640.;
        let setup = &mut self.drafts[self.mode as usize];
        let board = (setup.board.len() <= INLINE_BYTES)
            .then(|| setup.cards().ok())
            .flatten();
        let title = match &board {
            Some(cards) => {
                ["Board   ·   Flop", "Board   ·   Turn", "Board   ·   River"][cards.len() - 3]
            }
            None => "Board",
        };
        label(ui, pos2(x, y + 106.), title, 14., MUTED);
        let h = if small { 55. } else { 70. };
        let strip = rect(x, y + 126., w, h);
        let response = hit(ui, strip, "equity cards");
        if editor_link(ui, pos2(r.right(), y + 106.), "Pick cards", "equity") || response.clicked()
        {
            self.editor = Some((Editor::board(setup), setup.clone()));
        }
        let cw = ((w - 24.) / 5.).min(h * 0.78);
        for i in 0..5 {
            let slot = rect(x + (w - cw) * i as f32 / 4., strip.top(), cw, h);
            if let Some(c) = board.as_ref().and_then(|cards| cards.get(i)) {
                card(ui, slot, *c);
            } else {
                outline(ui, slot, 7, LINE);
            }
            if response.hovered() {
                outline(ui, slot.expand(2.), 8, MINT);
            }
        }
        let board_text = rect(x, strip.bottom() + 10., w, 34.);
        if input(ui, board_text, "Board", &mut setup.board, false) {
            self.invalidate(false);
        }
        board_text.bottom() + 36.
    }
}
