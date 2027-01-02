mod board;
pub(in crate::desktop::workspace::tools) use board::{
    GridChange, JointGrid, Lesson, PracticeGroup,
};
mod details;
mod grid;
mod options;
mod practice;
mod refine;
mod report;
mod result;
mod share;
use super::{Spot, amount, key, seat, title};
use crate::desktop::paint::*;
use chop_solver::{
    cards::{Card, parse_card},
    equity::combo_index,
};
use eframe::egui::*;
pub(in crate::desktop::workspace::tools) use share::local::{book, edit::Editor};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{Builder, JoinHandle},
    time::Duration,
};
use wsolver::table::{
    external::{Challenge, Decision, Options, Profile, Rule, Schedule, Stage, Values},
    heads_up::class_index,
};

struct Answer {
    lines: Vec<board::Start>,
    board: Option<board::Preview>,
    drill: Option<practice::Round>,
    round: u64,
    cards: [Card; 2],
    row: usize,
    decision: Decision,
    check: Challenge,
    hand: Values,
    profile: Arc<Profile>,
    refined: Vec<Option<Values>>,
    pending: Option<refine::Update>,
    stages: Vec<Stage>,
    earlier: Vec<Decision>,
    selection: usize,
    grid: Option<(usize, bool)>,
    compare: Option<usize>,
    report: report::View,
    fallback: f64,
}

enum Close {
    Played(super::Move),
    Shortcut(super::Move),
}
struct Job {
    close: Option<Close>,
    practice: bool,
    stop: Arc<AtomicBool>,
    message: Arc<Mutex<String>>,
    thread: Option<JoinHandle<Result<Answer, String>>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
enum Page {
    #[default]
    Off,
    Options(options::Choices),
    Busy(Job),
    Result(Box<Answer>),
    Error(String),
}
#[derive(Default)]
pub(super) struct Study {
    page: Page,
    prefs: options::Choices,
    transfer: Option<share::Page>,
}

impl Study {
    pub(super) fn on_board(&self) -> bool {
        matches!(&self.page,Page::Result(a) if a.board.is_some())
    }
    pub(super) fn setups(&mut self, ui: &Ui, b: Rect) -> bool {
        if !self.on_board()
            && self.transfer.is_none()
            && matches!(self.page, Page::Off | Page::Result(_) | Page::Error(_))
            && button(ui, b, "Setups", Some(BLUE))
        {
            self.transfer = Some(share::Page::default());
            ui.ctx().request_discard("Manage preflop setups");
            return true;
        }
        false
    }
    pub(super) fn configure(&mut self) {
        self.page = Page::Options(self.prefs);
    }
    pub(super) fn after_move(&mut self, spot: Spot, action: super::Move) {
        self.begin(spot, false, Some(Close::Shortcut(action)));
    }
    pub(super) fn start(&mut self, mut spot: Spot, practice: bool) {
        let close = if spot.pos().actor().is_none() {
            spot.line.pop().map(Close::Played)
        } else {
            None
        };
        self.begin(spot, practice, close);
    }
    fn begin(&mut self, spot: Spot, practice: bool, close: Option<Close>) {
        let schedule = self.prefs.schedule(&spot);
        let stop = Arc::new(AtomicBool::new(false));
        let message = Arc::new(Mutex::new("Setting up the game".into()));
        let (cancel, status) = (stop.clone(), message.clone());
        self.page = match Builder::new()
            .name("Preflop".into())
            .spawn(move || measure(spot, schedule, &cancel, |s| *status.lock().unwrap() = s))
        {
            Ok(thread) => Page::Busy(Job {
                close,
                practice,
                thread: Some(thread),
                stop,
                message,
            }),
            Err(e) => Page::Error(e.to_string()),
        }
    }
    pub(super) fn show(&mut self, ui: &mut Ui, head: Rect, area: Rect, spot: &mut Spot) -> bool {
        if let Some(t) = &mut self.transfer {
            if let Some(load) = &mut t.load {
                if let Some(out) = load.show(ui, head, area) {
                    if let Some((next, prefs, a)) = out {
                        *spot = next;
                        self.prefs = prefs;
                        self.page = Page::Result(a);
                        self.transfer = None;
                    } else {
                        t.load = None;
                    }
                    ui.ctx().request_discard("Leave board import");
                }
                return true;
            }
            if let Some(out) = t.show(ui, head, area, spot, self.prefs) {
                if let Some((next, prefs)) = out {
                    *spot = next;
                    self.page = Page::Off;
                    self.prefs = prefs;
                }
                self.transfer = None;
                ui.ctx().request_discard("Leave preflop setups");
            }
            return true;
        }
        if let Page::Options(edit) = &mut self.page {
            if let Some(ok) = edit.show(ui, head, area, spot) {
                if ok {
                    self.prefs = *edit;
                }
                self.page = Page::Off;
                ui.ctx().request_discard("Review preflop game");
            }
            return true;
        }
        if let Page::Busy(job) = &mut self.page {
            if job.thread.as_ref().unwrap().is_finished() {
                let out = job
                    .thread
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err("The preflop calculation stopped.".into()));
                self.page = if job.stop.load(Ordering::Relaxed) {
                    Page::Off
                } else {
                    match out {
                        Ok(mut a) => {
                            if let Some(close) = &job.close {
                                let (action, played) = match *close {
                                    Close::Played(a) => (a, true),
                                    Close::Shortcut(a) => (a, false),
                                };
                                let selection = a.lines.iter().position(|s| s.action == action);
                                if let Some(i) = selection
                                    && (!played || spot.line.last() == Some(&action))
                                {
                                    if played {
                                        spot.line.pop();
                                    }
                                    let mut board = board::Preview::new(
                                        a.cards,
                                        share::setup(spot, self.prefs),
                                    );
                                    board.selection = i;
                                    a.board = Some(board);
                                } else {
                                    self.page=Page::Error("This move did not leave a supported board study. Return to the hand and try another move.".into());
                                    ui.ctx().request_discard("Review the closing move");
                                    return true;
                                }
                            }
                            if job.practice {
                                a.drill = Some(practice::Round::start(&mut a));
                            }
                            Page::Result(Box::new(a))
                        }
                        Err(e) => Page::Error(e),
                    }
                };
                ui.ctx().request_discard("Preflop work ended");
                return true;
            }
            let msg = job.message.lock().unwrap().clone();
            if button(ui, head.with_min_x(head.right() - 138.), "Cancel", None)
                || key(ui, Key::Escape)
            {
                job.stop.store(true, Ordering::Relaxed);
            }
            let doing = if job.stop.load(Ordering::Relaxed) {
                "Stopping…"
            } else if job.practice {
                "Preparing practice…"
            } else {
                "Solving on this Mac…"
            };
            heading(ui, head.left_center(), doing, 19., TEXT);
            panel(ui, area);
            let inside = area.shrink(28.);
            heading(ui, inside.min + vec2(0., 20.), &msg, 22., MINT);
            let why = "Each calculation holds the earlier actions fixed. An extra calculation can revisit an earlier move before training the reply. Remaining players check to showdown.";
            paragraph(ui, inside.with_min_y(inside.top() + 59.), why, TEXT);
            readout(ui, inside, "preflop work", || {
                format!("{doing} {msg}. {why}")
            });
            ui.ctx().request_repaint_after(Duration::from_millis(38));
            return true;
        }
        if matches!(self.page, Page::Off) {
            return false;
        }
        if let Page::Result(a) = &mut self.page {
            if let Some(board) = &mut a.board {
                if !board.show(ui, head, area, &a.lines) {
                    a.board = None;
                    ui.ctx().request_discard("Return to preflop prices");
                }
                return true;
            }
            if let Some(mut drill) = a.drill.take() {
                if drill.show(ui, head, area, spot, a) {
                    a.drill = Some(drill);
                }
                return true;
            }
            if !matches!(a.report, report::View::Closed) {
                a.report = report::show(ui, head, area, spot, a);
                return true;
            }
            if let Some(i) = a.compare {
                a.compare = details::show(ui, head, area, spot, a, i);
                return true;
            }
            if let Some((mut h, focus)) = a.grid {
                let action = grid::show(ui, head, area, spot, a, &mut h, focus);
                if let Some(choose) = action {
                    if choose {
                        a.selection = h;
                    }
                    a.grid = None;
                    ui.ctx().request_discard("Show preflop hand prices");
                } else {
                    a.grid = Some((h, false));
                }
                return true;
            }
            if refine::show(ui, head, a) {
                result::show(ui, head, area, spot, a);
                return true;
            }
            if button(
                ui,
                rect(head.right() - 281., head.top(), 132., head.height()),
                "Practice five",
                Some(MINT),
            ) || key(ui, Key::P)
            {
                a.drill = Some(practice::Round::start(a));
                ui.ctx().request_discard("Begin preflop practice");
                return true;
            }
            if button(
                ui,
                rect(head.right() - 705., head.top(), 129., head.height()),
                "Solve report",
                None,
            ) || key(ui, Key::I)
            {
                a.report = report::View::Summary;
                ui.ctx().request_discard("Preflop training evidence");
                return true;
            }
            if button(
                ui,
                rect(head.right() - 568., head.top(), 142., head.height()),
                "Compare prices",
                None,
            ) || key(ui, Key::D)
            {
                a.compare = Some(0);
                ui.ctx().request_discard("Compare prices for this hand");
                return true;
            }
            if button(
                ui,
                rect(head.right() - 418., head.top(), 129., head.height()),
                "All 169 hands",
                Some(BLUE),
            ) || key(ui, Key::G)
            {
                a.grid = Some((a.selection, true));
                ui.ctx().request_discard("Choose a starting hand");
                return true;
            }
        }
        if button(
            ui,
            head.with_min_x(head.right() - 141.),
            "Back to moves",
            None,
        ) || key(ui, Key::Escape)
        {
            self.page = Page::Off;
            ui.ctx().request_discard("Review public play");
            return true;
        }
        match &mut self.page {
            Page::Error(e) => {
                heading(
                    ui,
                    head.left_center(),
                    "Could not finish this reply",
                    19.,
                    TEXT,
                );
                paragraph(ui, area, e.as_str(), CORAL);
                readout(ui, area, "preflop error", || {
                    format!("Could not finish this reply. {e}")
                });
            }
            Page::Result(a) => {
                result::show(ui, head, area, spot, a);
                let next = rect(area.right() - 176., area.bottom() - 146., 158., 34.);
                if !a.lines.is_empty()
                    && (button(ui, next, "Choose flop", Some(MINT)) || key(ui, Key::F))
                {
                    a.board = Some(board::Preview::new(
                        grid::data(a, a.selection).0,
                        share::setup(spot, self.prefs),
                    ));
                    ui.ctx().request_discard("Choose a flop from this line");
                }
            }
            _ => {}
        }
        true
    }
}

fn measure(
    spot: Spot,
    settings: Schedule,
    stop: &AtomicBool,
    report: impl Fn(String),
) -> Result<Answer, String> {
    let full = spot.line.len();
    let route = settings
        .solve(&spot.game, &spot.line, stop, |at, p| {
            if p.batch == 1 || p.batch % 4 == 0 {
                let name = if at == full {
                    "Your reply"
                } else {
                    "Earlier play"
                };
                let count = if at == full {
                    settings.reply_batches
                } else {
                    settings.opening.batches
                };
                report(format!(
                    "{name}   ·   After {at} moves   ·   Batch {} of {count}",
                    p.batch
                ));
            }
        })?
        .ok_or("Stopped.")?;
    let fit = route.reply;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(settings.opening.threads)
        .build()
        .map_err(|e| e.to_string())?;
    let price = fit.pricing(&[])?;
    let cards = [parse_card("Kc")?, parse_card("Qd")?];
    let id = combo_index(cards[0], cards[1]);
    report("Checking all 169 starting hands on new deals".into());
    let check = price
        .challenge(fit.next(), 1024, 65536, &pool, stop)?
        .ok_or("Stopped.")?;
    report("Pricing the hand on another 65,536 deals".into());
    let hand = price
        .estimate(id as u16, check.test.end, 65536, &pool, stop)?
        .ok_or("Stopped.")?;
    let fallback = fit
        .fixed()
        .steps()
        .iter()
        .map(|s| s.fallback)
        .fold(0., f64::max);
    let decision = price.decision().clone();
    drop(price);
    Ok(Answer {
        lines: board::starts(&fit, &decision),
        board: None,
        drill: None,
        round: 0,
        profile: Arc::new(fit),
        refined: vec![None; 169],
        pending: None,
        cards,
        row: class_index(id).unwrap(),
        selection: class_index(id).unwrap(),
        grid: None,
        compare: None,
        report: report::View::Closed,
        decision,
        check,
        hand,
        stages: route.stages,
        earlier: route.earlier,
        fallback,
    })
}
