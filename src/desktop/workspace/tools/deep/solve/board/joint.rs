use super::*;
use crate::desktop::jobs::Job;
use rayon::ThreadPoolBuilder;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
use wsolver::table::turn::{Chips, Prepared};

mod budget;
mod result;
use result::Answer;

const ROUNDS: u32 = 64;
const LIMIT: usize = 1024 << 20;

enum Phase {
    Setup(Box<Game>),
    Prices(Box<Answer>),
}

struct Info {
    seats: [&'static str; 2],
    chips: Chips,
    board: [Card; 4],
    hand: [Card; 2],
    menu: String,
    folded: usize,
    workers: usize,
}

struct Game {
    info: Info,
    prepared: Prepared,
}

pub(super) struct Session {
    stop: Arc<AtomicBool>,
    job: Job<Phase>,
    progress: Arc<AtomicU32>,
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
        board: Result<Board, &'static str>,
        budget: Budget,
        hand: [Card; 2],
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let job = Job::start(ctx, move || {
            let board = board?;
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
                folded: n - 2,
                workers: budget.limits.threads,
            };
            let pool = ThreadPoolBuilder::new()
                .num_threads(budget.limits.threads)
                .build()
                .map_err(|e| e.to_string())?;
            let prepared = turn
                .prepare(budget.sizes.levels(2), &pool, &cancel)?
                .ok_or("Study stopped.")?;
            Ok(Phase::Setup(Box::new(Game { info, prepared })))
        });
        Self {
            stop,
            job,
            progress: Arc::new(AtomicU32::new(0)),
            result: None,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect) -> bool {
        heading(ui, head.left_center(), "Turn + river", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 158.),
            "Back to turn",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        if self.result.is_none() {
            self.result = self.job.poll(ui.ctx());
        }

        match &self.result {
            Some(Ok(Phase::Setup(game))) => {
                game.preview(ui, area);
                let slot = rect(head.right() - 341., head.top(), 173., head.height());
                let fits = game.prepared.cost().bytes() <= LIMIT;
                let note = if fits {
                    "DCFR+    ·    64 rounds    ·    1,024 MiB limit"
                } else {
                    "Over 1,024 MiB. Try fewer sizes in Board options."
                };
                right(
                    ui,
                    slot.left_center() - vec2(17., 0.),
                    note,
                    15.,
                    if fits { MUTED } else { GOLD },
                );
                readout(ui, head, "joint limit", || note.to_owned());
                if fits && (button(ui, slot, "Solve both", Some(MINT)) || key(ui, Key::S)) {
                    let Some(Ok(Phase::Setup(game))) = self.result.take() else {
                        unreachable!()
                    };
                    let stop = self.stop.clone();
                    let progress = self.progress.clone();
                    progress.store(1, Ordering::Relaxed);
                    self.job = Job::start(ui.ctx(), move || {
                        let a = Answer::solve(*game, &progress, &stop)?;
                        Ok(Phase::Prices(Box::new(a)))
                    });
                    ui.ctx().request_discard("Solve both streets");
                }
            }
            Some(Ok(Phase::Prices(a))) => a.show(ui, area),
            Some(Err(e)) => {
                panel(ui, area);
                paragraph(ui, area.shrink(26.), e, CORAL);
                readout(ui, area, "joint issue", || e.clone());
            }
            None => {
                panel(ui, area);
                let done = self.progress.load(Ordering::Relaxed);
                let s = match done {
                    0 => "Checking private hands and earlier folds…".to_owned(),
                    1 => "Preparing all possible rivers…".to_owned(),
                    _ => format!(
                        "Solving both streets    ·    {} of {ROUNDS} rounds",
                        done - 1
                    ),
                };
                let at = area.left_center() + vec2(34., -24.);
                heading(ui, at, &s, 19., MINT);
                let bar = rect(at.x, at.y + 34., area.width() - 68., 9.);
                ui.painter().rect_filled(bar, 5, rgb(46, 63, 80));
                if done > 1 {
                    ui.painter().rect_filled(
                        bar.with_max_x(
                            bar.left() + bar.width() * (done - 1) as f32 / ROUNDS as f32,
                        ),
                        5,
                        MINT,
                    );
                }
                label(
                    ui,
                    at + vec2(0., 73.),
                    "Back to turn stops the calculation and keeps your hand.",
                    15.,
                    MUTED,
                );
                readout(ui, area, "joint prepare", || s.clone());
            }
        }
        false
    }
}
