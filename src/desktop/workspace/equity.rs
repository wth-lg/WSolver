//! Equity owns its draft. Study is only read on entry or an explicit copy.
mod call;
mod report;
mod table;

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
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};
use wsolver::equity::{self, Options, omaha};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Mode {
    Pair(Game),
    Multiway,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Game {
    Postflop,
    Preflop,
    Omaha,
    Call,
}

enum Answer {
    Pair(Box<Report>),
    Call(call::Report),
    Multiway(table::Summary),
    ExactLimit(u128),
    Cancelled,
}

struct Job {
    rx: Receiver<Result<Answer, String>>,
    cancel: Arc<AtomicBool>,
}

impl Job {
    fn start(
        ctx: &Context,
        work: impl FnOnce(&AtomicBool) -> Result<Answer, String> + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(work(&stop));
            ctx.request_repaint();
        });
        Self { rx, cancel }
    }
}

pub struct Calculator {
    drafts: [Setup; 4],
    wager: String,
    testing: bool,
    table: table::Draft,
    sampling: table::Sampling,
    mode: Mode,
    editor: Option<(Editor, Setup)>,
    result: Option<Result<Answer, String>>,
    job: Option<Job>,
    requested: bool,
}

fn example(mode: Game) -> Setup {
    let (board, oop, ip) = match mode {
        Game::Call => return call::example(),
        Game::Preflop => ("", "AsAh", "KdKc"),
        Game::Omaha => (
            "Ah 7h 2c",
            "KhQhJcTc:0.5,AdAs9d8d,AhJsKsQd",
            "Ac7d6s5s,KhTh9s8s:0.5,Ad7s6d5d:0.25",
        ),
        Game::Postflop => (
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
            drafts: [
                study.clone(),
                example(Game::Preflop),
                example(Game::Omaha),
                call::example(),
            ],
            wager: "100".into(),
            testing: false,
            table: table::Draft::preflop(),
            sampling: table::Sampling::default(),
            mode: Mode::Pair(Game::Postflop),
            editor: None,
            result: None,
            job: None,
            requested: true,
        }
    }

    pub fn copy_study(&mut self, study: &Setup) {
        self.mode = Mode::Pair(Game::Postflop);
        self.drafts[Game::Postflop as usize].clone_from(study);
        self.invalidate(true);
    }

    fn invalidate(&mut self, run: bool) {
        self.result = None;
        self.testing = false;
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.requested = run;
    }

    fn busy(&self) -> bool {
        self.requested
            || self
                .job
                .as_ref()
                .is_some_and(|job| !job.cancel.load(Ordering::Relaxed))
    }

    // Keep one worker across all modes. Retire its answer even if the user
    // edits the draft back to its original text before the worker finishes.
    fn poll(&mut self, ctx: &Context) {
        if let Some(job) = &self.job {
            let value = match job.rx.try_recv() {
                Ok(report) => report,
                Err(TryRecvError::Disconnected) => {
                    Err("Calculation stopped. Try smaller ranges.".into())
                }
                Err(TryRecvError::Empty) => return,
            };
            if !job.cancel.load(Ordering::Relaxed) {
                self.result = Some(value);
                ctx.request_repaint();
            }
            self.job = None;
        }
        if std::mem::take(&mut self.requested) {
            match self.start(ctx) {
                Ok(job) => self.job = Some(job),
                Err(message) => self.result = Some(Err(message)),
            }
        }
    }

    fn start(&self, ctx: &Context) -> Result<Job, String> {
        let Mode::Pair(game) = self.mode else {
            let draft = self.table.snapshot()?;
            let sample = self.sampling.options();
            return Ok(Job::start(ctx, move |stop| draft.calculate(stop, sample)));
        };
        let setup = &self.drafts[game as usize];
        if setup.board.len() + setup.oop.len() + setup.ip.len() > wsolver::MAX_INPUT_BYTES {
            return Err("Equity input exceeds 1 MiB. Shorten the inputs and try again.".into());
        }
        let board = setup.board.clone();
        let oop = setup.oop.clone();
        let ip = setup.ip.clone();
        let testing = self.testing;
        Ok(Job::start(ctx, move |stop| {
            let options = Options::default();
            let ranges = [oop.as_str(), ip.as_str()];
            let report = match game {
                Game::Call => return call::calculate(&board, ranges, stop, testing),
                Game::Preflop => {
                    equity::preflop::calculate(ranges, options.threads).map(Report::preflop)
                }
                Game::Postflop => {
                    equity::calculate(&board, ranges, options).and_then(Report::holdem)
                }
                Game::Omaha => omaha::calculate(&board, ranges, options).and_then(Report::omaha),
            }?;
            Ok(Answer::Pair(Box::new(report)))
        }))
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        if self.testing && self.call_practice(ui, body, gap) {
            return;
        }
        let width = match self.mode {
            Mode::Pair(_) => (body.width() * 0.255).clamp(266., 332.),
            Mode::Multiway => (body.width() * 0.34).clamp(340., 412.),
        };
        let left = body.with_max_x(body.left() + width);
        let main = body.with_min_x(left.right() + gap);
        if let Mode::Pair(game) = self.mode
            && let Some((editor, draft)) = &mut self.editor
            && editor.show(ui.ctx(), draft)
        {
            let setup = &mut self.drafts[game as usize];
            if *draft != *setup {
                std::mem::swap(draft, setup);
                self.invalidate(false);
            }
            self.editor = None;
        }
        panel(ui, left);
        let setup = left.shrink(16.);
        self.modes(ui, setup);
        let Mode::Pair(game) = self.mode else {
            ui.push_id("multiway", |ui| self.multiway(ui, setup, main));
            return;
        };
        ui.push_id(("equity setup", self.mode), |ui| {
            if game == Game::Call {
                self.call_form(ui, setup);
            } else {
                self.form(ui, setup, game);
            }
        });
        self.poll(ui.ctx());
        if game == Game::Call {
            self.call_result(ui, main, gap);
            return;
        }
        if let Some(Ok(Answer::Pair(report))) = &mut self.result {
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
            _ if self.busy() => (
                "Calculating equity…",
                if game == Game::Preflop {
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
            } else if game == Game::Preflop {
                "Two hands can only meet if they share no cards."
            } else {
                "Hands that overlap the board or every opponent are blocked."
            },
            15.,
            MUTED,
        );
    }

    fn modes(&mut self, ui: &Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        let step = (r.width() + 6.) / 2.;
        heading(ui, pos2(x, y + 15.), "Equity setup", 20., TEXT);
        match self.mode {
            Mode::Pair(game) => {
                if button(ui, rect(r.right() - 84., y, 84., 30.), "Example", None) {
                    if game == Game::Call {
                        self.wager = "100".into();
                    }
                    self.drafts[game as usize] = example(game);
                    self.invalidate(true);
                }
            }
            Mode::Multiway => right(ui, pos2(r.right(), y + 15.), "2–9 seats", 14., MINT),
        }
        for (i, (mode, name)) in [
            (Mode::Pair(Game::Postflop), "Hold’em"),
            (Mode::Pair(Game::Preflop), "Preflop"),
            (Mode::Pair(Game::Omaha), "Omaha 4"),
            (Mode::Multiway, "Multiway"),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.mode == mode
                || (mode == Mode::Pair(Game::Omaha) && self.mode == Mode::Pair(Game::Call));
            if button(
                ui,
                rect(
                    x + step * (i % 2) as f32,
                    y + 40. + 36. * (i / 2) as f32,
                    step - 6.,
                    30.,
                ),
                name,
                active.then_some(MINT),
            ) && !active
            {
                self.mode = mode;
                self.invalidate(true);
                ui.ctx().request_discard("Changed equity mode");
            }
        }
        if matches!(self.mode, Mode::Pair(Game::Omaha | Game::Call)) {
            self.omaha_modes(ui, r);
        }
    }

    fn form(&mut self, ui: &mut Ui, r: Rect, game: Game) {
        let r = if game == Game::Omaha {
            r.with_min_y(r.top() + 40.)
        } else {
            r
        };
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let start = if game == Game::Preflop {
            heading(
                ui,
                pos2(x, y + 132.),
                "Hold’em  ·  No board cards",
                16.,
                TEXT,
            );
            paragraph(
                ui,
                rect(x, y + 152., w, 62.),
                "All 1,712,304 boards count for each matchup. “Use Study” loads a postflop spot.",
                MUTED,
            );
            y + 237.
        } else {
            self.board(ui, r, game)
        };
        let step = (r.bottom() - start - 103.) / 2.;
        for (i, seat) in [Seat::First, Seat::Second].into_iter().enumerate() {
            let field = rect(x, start + step * i as f32, w, step - 35.);
            let setup = &mut self.drafts[game as usize];
            let name = if game == Game::Preflop {
                ["First seat", "Second seat"][i]
            } else {
                seat.label()
            };
            label(ui, pos2(x, field.top() - 16.), name, 13., MUTED);
            if game != Game::Omaha
                && let Some(range) =
                    range_editor(ui, pos2(r.right(), field.top() - 16.), seat, setup)
            {
                self.editor = Some((range, setup.clone()));
            }
            if input(ui, field, name, seat.text(setup), true) {
                self.invalidate(false);
            }
        }
        let note = if game == Game::Omaha {
            "Enter four cards per hand, like AsKdQhJs:0.5. Separate hands with commas."
        } else {
            "Use AKs for matching suits, AKo for different suits or AA:0.5 for aces at half weight."
        };
        paragraph(ui, rect(x, r.bottom() - 121., w, 69.), note, MUTED);
        let action = rect(x, r.bottom() - 42., w, 42.);
        if self.busy() {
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

    fn board(&mut self, ui: &mut Ui, r: Rect, game: Game) -> f32 {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let small = r.height() < 640.;
        let setup = &mut self.drafts[game as usize];
        let board = (setup.board.len() <= INLINE_BYTES)
            .then(|| setup.cards().ok())
            .flatten();
        let title = match &board {
            Some(cards) => {
                ["Board   ·   Flop", "Board   ·   Turn", "Board   ·   River"][cards.len() - 3]
            }
            None => "Board",
        };
        label(ui, pos2(x, y + 126.), title, 14., MUTED);
        let h = if small { 50. } else { 70. };
        let strip = rect(x, y + 144., w, h);
        let response = hit(ui, strip, "equity cards");
        if editor_link(ui, pos2(r.right(), y + 126.), "Pick cards", "equity") || response.clicked()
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
