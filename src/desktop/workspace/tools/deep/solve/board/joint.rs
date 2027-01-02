use super::*;
use crate::desktop::jobs::Job;
use rayon::ThreadPoolBuilder;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
use wsolver::table::turn::{Chips, Prepared};

mod budget;
mod lesson;
mod local;
mod portable;
mod reopen;
mod revise;
pub(in crate::desktop::workspace::tools) use lesson::Lesson;
use wsolver::table::external::board::BoardStudy;
mod river;
use river::{Editor, River};
mod result;
use result::{Answer, Trace};

mod settings;
use settings::Tuning;

enum Phase {
    Setup(Box<Game>),
    Prices(Box<Answer>),
}

#[derive(Clone)]
struct Info {
    seats: [&'static str; 2],
    chips: Chips,
    board: [Card; 4],
    hand: [Card; 2],
    menu: String,
    river: River,
    folded: usize,
}

struct Game {
    reserved: usize,
    source: Result<BoardStudy, String>,
    receipt: Option<Result<usize, String>>,
    save: Option<Box<local::Save>>,
    info: Info,
    prepared: Prepared,
    turn_sizes: sizes::Menu,
    editor: Option<Editor>,
    turn_edit: Option<sizes::Menu>,
    turn_error: Option<&'static str>,
}

pub(super) struct Session {
    previous: Option<revise::Previous>,
    back: &'static str,
    stop: Arc<AtomicBool>,
    tuning: Tuning,
    edit: Option<Tuning>,
    job: Job<Phase>,
    progress: Arc<Trace>,
    result: Option<Result<Phase, String>>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Session {
    pub(super) fn new(
        ctx: &Context,
        board: Result<(Board, Result<BoardStudy, String>), &'static str>,
        budget: Budget,
        hand: [Card; 2],
    ) -> Self {
        Self::prepare(ctx, budget, hand, "Back to turn", None, move |_| {
            board.map_err(String::from)
        })
    }
    fn prepare(
        ctx: &Context,
        budget: Budget,
        hand: [Card; 2],
        back: &'static str,
        restored: Option<(Tuning, River)>,
        source: impl FnOnce(&AtomicBool) -> Result<(Board, Result<BoardStudy, String>), String>
        + Send
        + 'static,
    ) -> Self {
        let (tuning, river) = restored.unwrap_or((Tuning::new(budget.limits.threads), River::Same));
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let job = Job::start(ctx, move || {
            let (board, origin) = source(&cancel)?;
            let turn = board.joint_turn()?;
            let table = board.line().game();
            let n = table.stacks.len();
            let button = if n == 2 { 0 } else { n - 3 };
            let info = Info {
                seats: turn
                    .seats()
                    .map(|i| seat(n, (i + n + button - table.button) % n)),
                chips: turn.chips(),
                board: board.cards().try_into().unwrap(),
                hand,
                menu: budget.sizes.summary(2),
                river,
                folded: n - 2,
            };
            let pool = ThreadPoolBuilder::new()
                .num_threads(tuning.workers)
                .build()
                .map_err(|e| e.to_string())?;
            let mut prepared = turn
                .prepare(river.levels(budget.sizes), &pool, &cancel)?
                .ok_or("Study stopped.")?;
            if river == River::Cached {
                prepared.cache_checkdown(true)?;
            }
            Ok(Phase::Setup(Box::new(Game {
                info,
                prepared,
                source: origin,
                reserved: 0,
                receipt: None,
                save: None,
                turn_sizes: budget.sizes,
                editor: None,
                turn_edit: None,
                turn_error: None,
            })))
        });
        Self {
            back,
            stop,
            job,
            tuning,
            edit: None,
            progress: Arc::new(Trace::default()),
            result: None,
            previous: None,
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, head: Rect, area: Rect) -> bool {
        if let Some(Ok(Phase::Setup(game))) = &mut self.result
            && let Some(form) = &mut game.save
        {
            if form.show(ui, head, area) {
                game.save = None;
                ui.ctx().request_discard("Return to the turn");
            }
            return false;
        }
        if let Some(Ok(Phase::Setup(game))) = &mut self.result
            && game.turn_editor(ui, head, area)
        {
            return false;
        }
        if let Some(Ok(Phase::Setup(game))) = &mut self.result
            && game.editor.is_some()
        {
            game.river_editor(ui, head, area);
            return false;
        }
        if let Some(draft) = &mut self.edit
            && let Some(Ok(Phase::Setup(game))) = &self.result
        {
            if let Some(apply) = draft.show(ui, head, area, game.bytes()) {
                if apply {
                    self.tuning = *draft;
                }
                self.edit = None;
                ui.ctx().request_discard("Back to the turn and river");
            }
            return false;
        }
        if let Some(Ok(Phase::Prices(answer))) = &mut self.result
            && answer.navigate(ui, head, area)
        {
            return false;
        }
        let tuning = self.tuning;
        if let Some(leave) = self.navigation(ui, head) {
            return leave;
        }
        let solve = if self.previous.is_some() {
            "Replace solve"
        } else {
            "Solve both"
        };
        match &mut self.result {
            Some(Ok(Phase::Setup(game))) => {
                if game.preview(ui, area, tuning) {
                    game.editor = Some(Editor::default());
                    ui.ctx().request_discard("Review river bets");
                    return false;
                }
                let slot = rect(head.right() - 341., head.top(), 173., head.height());
                let fits = game.bytes() <= tuning.bytes();
                let settings = rect(slot.left() - 169., head.top(), 159., head.height());
                let note = if !fits {
                    format!("Over {} MiB. Raise the limit.", tuning.mb)
                } else if let Some(goal) = tuning.goal() {
                    format!(
                        "{}    ·    {} max    ·    {goal}",
                        tuning.label(),
                        tuning.rounds
                    )
                } else {
                    format!(
                        "{}    ·    {} rounds    ·    {} MiB",
                        tuning.label(),
                        tuning.rounds,
                        tuning.mb
                    )
                };
                right(
                    ui,
                    settings.left_center() - vec2(16., 0.),
                    &note,
                    15.,
                    if fits { MUTED } else { GOLD },
                );
                readout(ui, head, "joint limit", || note.clone());
                if button(ui, settings, "Solve settings", None) || key(ui, Key::M) {
                    game.receipt = None;
                    self.edit = Some(tuning);
                    ui.ctx().request_discard("Review solver settings");
                    return false;
                }
                if fits && (button(ui, slot, solve, Some(MINT)) || key(ui, Key::S)) {
                    let Some(Ok(Phase::Setup(game))) = self.result.take() else {
                        unreachable!()
                    };
                    let stop = self.stop.clone();
                    let progress = self.progress.clone();
                    progress.done.store(1, Ordering::Relaxed);
                    self.job = Job::start(ui.ctx(), move || {
                        let a = Answer::solve(*game, tuning, &progress, stop)?;
                        Ok(Phase::Prices(Box::new(a)))
                    });
                    ui.ctx().request_discard("Solve both streets");
                }
            }
            Some(Ok(Phase::Prices(a))) => {
                let note = format!("{}    ·    {} rounds", tuning.label(), a.rounds());
                right(ui, head.right_center() - vec2(178., 0.), &note, 15., MUTED);
                readout(ui, head, "used method", || note.clone());
                a.show(ui, area)
            }
            Some(Err(e)) => {
                panel(ui, area);
                paragraph(ui, area.shrink(26.), e.as_str(), CORAL);
                readout(ui, area, "joint issue", || e.clone());
            }
            None => {
                panel(ui, area);
                let done = self.progress.done.load(Ordering::Relaxed);
                let s = match done {
                    0 => "Checking private hands and earlier folds…".to_owned(),
                    1 if self.previous.is_some() => "Reusing the previous river cards…".to_owned(),
                    1 => "Preparing all possible rivers…".to_owned(),
                    _ => format!(
                        "{}    ·    {} of {} rounds",
                        tuning.label(),
                        done - 1,
                        tuning.rounds
                    ),
                };
                let at = area.left_center() + vec2(34., -24.);
                heading(ui, at, &s, 19., MINT);
                let bar = rect(at.x, at.y + 34., area.width() - 68., 9.);
                ui.painter().rect_filled(bar, 5, rgb(46, 63, 80));
                if done > 1 {
                    ui.painter().rect_filled(
                        bar.with_max_x(
                            bar.left() + bar.width() * (done - 1) as f32 / tuning.rounds as f32,
                        ),
                        5,
                        MINT,
                    );
                }
                let help = if self.stop.load(Ordering::Relaxed) {
                    "Stopping. Your previous result is safe."
                } else if self.previous.is_some() {
                    "Press Escape to stop and keep your previous result."
                } else {
                    "Press Escape to stop and return."
                };
                label(ui, at + vec2(0., 73.), help, 15., MUTED);
                let mut speech = format!("{s}. {help}");
                if let Some((round, gap)) = self.progress.last() {
                    let value = format!("Last check at round {round}    ·    Gap {gap:.5}% of pot");
                    right(ui, pos2(bar.right(), at.y + 73.), &value, 15., TEXT);
                    speech += &format!(". {value}.");
                }
                readout(ui, area, "joint prepare", || speech.clone());
            }
        }
        false
    }
}
