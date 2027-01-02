use super::*;
use crate::desktop::jobs::Job;
use rayon::ThreadPoolBuilder;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wsolver::table::turn::{Chips, Prepared};

mod budget;

struct Info {
    seats: [&'static str; 2],
    chips: Chips,
    board: [Card; 4],
    hand: [Card; 2],
    menu: String,
    folded: usize,
}

struct Game {
    info: Info,
    prepared: Prepared,
}

pub(super) struct Session {
    stop: Arc<AtomicBool>,
    job: Job<Game>,
    result: Option<Result<Game, String>>,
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
            };
            let pool = ThreadPoolBuilder::new()
                .num_threads(budget.limits.threads)
                .build()
                .map_err(|e| e.to_string())?;
            let prepared = turn
                .prepare(budget.sizes.levels(2), &pool, &cancel)?
                .ok_or("Study stopped.")?;
            Ok(Game { info, prepared })
        });
        Self {
            stop,
            job,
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
            Some(Ok(game)) => game.preview(ui, area),
            Some(Err(e)) => {
                panel(ui, area);
                paragraph(ui, area.shrink(26.), e, CORAL);
                readout(ui, area, "joint issue", || e.clone());
            }
            None => {
                panel(ui, area);
                let s = "Checking private hands and earlier folds…";
                heading(ui, area.left_center() + vec2(32., 0.), s, 19., MINT);
                readout(ui, area, "joint prepare", || s.to_owned());
            }
        }
        false
    }
}
