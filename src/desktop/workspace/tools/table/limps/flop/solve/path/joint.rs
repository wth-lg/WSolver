//! Same turn, different future decisions.
mod result;
use super::super::Screen;
use super::{FULL, bb, key};
use crate::desktop::paint::*;
use chop_solver::equity::combo_index;
use eframe::egui::*;
use rayon::ThreadPoolBuilder;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
use wsolver::{
    postflop::update::Schedule,
    table::{
        sampled::six::flop::Flop,
        streets::{Level, Size, Sizes},
        turn::{Decision, Options, Plan, Solution},
    },
};

const LIMIT: usize = 1280 * 1024 * 1024;
const ROUNDS: u32 = 100;

#[derive(Clone, Copy)]
struct Spot {
    board: [u8; 4],
    pair: [u8; 2],
    bet: u32,
}
impl Spot {
    fn id(self) -> u16 {
        combo_index(self.pair[0], self.pair[1]) as u16
    }
}

struct Game {
    solved: Solution,
    start: Decision,
}
struct ResultView {
    spot: Spot,
    both: Game,
    only: Game,
}
pub(super) struct Panel {
    spot: Spot,
    run: Screen<ResultView>,
    progress: Arc<AtomicU32>,
}

fn train(
    line: &Flop,
    spot: Spot,
    progress: &AtomicU32,
    stop: &AtomicBool,
) -> Result<ResultView, String> {
    let pool = ThreadPoolBuilder::new()
        .num_threads(8)
        .build()
        .map_err(|_| "Unable to start the turn workers.")?;
    let mut menu = Sizes {
        turn: vec![Level {
            common: vec![Size::To(spot.bet)],
            ..Default::default()
        }],
        river: vec![Level {
            common: vec![Size::Pot(5000)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let full = Arc::new(Plan::from_line(line, &menu, LIMIT, &pool, stop)?.ok_or("Stopped.")?);
    if full.cell(0, None, spot.id(), 1).is_none() {
        return Err("Choose a pair that reaches this turn and a legal turn bet.".into());
    }
    let fit = |p: Arc<Plan>, offset| {
        let options = Options {
            method: Schedule::DcfrPlus.into(),
            rounds: ROUNDS,
            check_every: 0,
            target: None,
            bytes: LIMIT,
        };
        let solved = p
            .train(options, &pool, stop, |x| {
                progress.store(offset + x.round, Ordering::Relaxed)
            })?
            .ok_or("Stopped.")?;
        let start = solved.inspect(0, None, &pool, stop)?.ok_or("Stopped.")?;
        if start.hand(spot.id()).is_none() {
            return Err("No opponent hands support this pair.");
        }
        Ok(Game { solved, start })
    };
    let both = fit(full.clone(), 0)?;
    menu.river.clear();
    let check = Plan::new(full.runouts().clone(), full.chips(), &menu)?;
    let only = fit(
        Arc::new(
            check
                .cache_checkdown(LIMIT, &pool, stop)?
                .ok_or("Stopped.")?,
        ),
        ROUNDS,
    )?;
    Ok(ResultView { spot, both, only })
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.run.stop();
    }
}

impl Panel {
    pub(super) fn new(line: &Flop, [a, b, c]: [u8; 3], pair: [u8; 2], bet: u32) -> Self {
        let spot = Spot {
            board: [a, b, c, line.community()[3]],
            pair,
            bet,
        };
        let progress = Arc::new(AtomicU32::new(0));
        let status = progress.clone();
        let f = line.clone();
        let run = Screen::launch(move |stop| train(&f, spot, &status, stop));
        Self {
            spot,
            run,
            progress,
        }
    }
    pub(super) fn show(&mut self, ui: &mut Ui, row: Rect, area: Rect) -> bool {
        if key(ui, Key::Escape) {
            return true;
        }
        if self.run.running(
            ui,
            row,
            area,
            "Turn and river",
            "Comparing two games from the same turn",
        ) {
            let n = self.progress.load(Ordering::Relaxed);
            let r = Rect::from_center_size(area.center(), vec2(480., 204.));
            let status = if n == 0 {
                "Preparing the six ranges".into()
            } else if n <= ROUNDS {
                format!("With river bets   ·   {n} of {ROUNDS} rounds")
            } else {
                format!("No river bets   ·   {} of {ROUNDS} rounds", n - ROUNDS)
            };
            for (i, &c) in self.spot.board.iter().chain(&self.spot.pair).enumerate() {
                let x = if i < 4 {
                    i as f32 * 74.
                } else {
                    (i - 4) as f32 * 74. + 338.
                };
                card(ui, rect(r.left() + x, r.top(), 66., 92.), c);
            }
            heading(ui, r.min + vec2(0., 133.), &status, 19., TEXT);
            let line = rect(r.left(), r.top() + 155., r.width(), 9.);
            ui.painter().rect_filled(line, 4, WELL);
            ui.painter().rect_filled(
                line.with_max_x(line.left() + line.width() * n as f32 / (2 * ROUNDS) as f32),
                4,
                MINT,
            );
            label(
                ui,
                r.min + vec2(0., 190.),
                "Eight workers   ·   DCFR+   ·   Earlier choices stay fixed",
                14.,
                MUTED,
            );
            readout(ui, r, "joint progress", || {
                format!("Comparing river bets. {status}. Eight workers. DCFR+.")
            });
            return false;
        }
        if button(
            ui,
            row.with_min_x(row.right() - 162.),
            "Back to cards",
            None,
        ) {
            return true;
        }
        match &mut self.run {
            Screen::Ready(view) => view.show(ui, row, area),
            Screen::Error(message) => {
                panel(ui, area);
                heading(ui, area.min + vec2(25., 42.), "Turn and river", 21., TEXT);
                label(ui, area.min + vec2(25., 89.), &message, 15., CORAL);
                readout(ui, area, "turn error", || message.clone());
            }
            _ => {}
        }
        false
    }
}
