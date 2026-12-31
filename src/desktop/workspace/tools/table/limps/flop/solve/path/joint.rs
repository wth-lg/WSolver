//! Same turn, different future decisions.
mod changes;
mod guide;
mod result;
use super::super::super::play::timeline::Log;
mod hands;
mod settings;
mod walk;
use super::super::Screen;
use super::{FULL, bb, key};
use crate::desktop::paint::*;
use chop_solver::equity::combo_index;
use eframe::egui::*;
use rayon::ThreadPoolBuilder;
use settings::Config;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
use wsolver::table::{
    sampled::six::flop::Flop,
    streets::{Level, Size, Sizes},
    turn::{Decision, Options, Plan, Solution},
};

const LIMIT: usize = 1280 * 1024 * 1024;

#[derive(Clone, Copy)]
struct Spot {
    board: [u8; 4],
    pair: [u8; 2],
    bet: u32,
    config: Config,
}
impl Spot {
    fn id(self) -> u16 {
        combo_index(self.pair[0], self.pair[1]) as u16
    }
}

struct Game {
    solved: Arc<Solution>,
    start: Arc<Decision>,
}
struct ResultView {
    spot: Spot,
    both: Game,
    only: Game,
}
pub(super) struct Panel {
    spot: Spot,
    walk: Option<Box<walk::Walk>>,
    prior: Log,
    history: bool,
    reading: bool,
    changes: Option<changes::List>,
    hands: Option<Box<hands::GridView>>,
    draft: Option<Config>,
    previous: Option<Box<ResultView>>,
    run: Screen<ResultView>,
    progress: Arc<AtomicU32>,
}

enum Source<'a> {
    Fresh(&'a Flop),
    Same(&'a Plan),
}

fn train(
    line: Source<'_>,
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
            common: vec![spot.config.price()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let full = Arc::new(match line {
        Source::Fresh(f) => Plan::from_line(f, &menu, LIMIT, &pool, stop)?.ok_or("Stopped.")?,
        Source::Same(plan) => Plan::new(plan.runouts().clone(), plan.chips(), &menu)?,
    });
    if full.cell(0, None, spot.id(), 1).is_none() {
        return Err("Choose a pair that reaches this turn and a legal turn bet.".into());
    }
    let fit = |p: Arc<Plan>, offset| {
        let options = Options {
            method: spot.config.method,
            rounds: spot.config.rounds,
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
        Ok(Game {
            solved: Arc::new(solved),
            start: Arc::new(start),
        })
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
        spot.config.rounds,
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
            config: Config::default(),
        };
        let progress = Arc::new(AtomicU32::new(0));
        let status = progress.clone();
        let f = line.clone();
        let run = Screen::launch(move |stop| train(Source::Fresh(&f), spot, &status, stop));
        Self {
            spot,
            run,
            progress,
            prior: Log::turn(line, pair, spot.board),
            history: false,
            reading: false,
            changes: None,
            walk: None,
            hands: None,
            draft: None,
            previous: None,
        }
    }
    fn restart(&mut self, config: Config) {
        let Screen::Ready(view) = &self.run else {
            return;
        };
        let plan = view.both.solved.plan().clone();
        let next = Spot {
            config,
            ..view.spot
        };
        self.spot = next;
        self.progress.store(0, Ordering::Relaxed);
        let progress = self.progress.clone();
        let job = Screen::launch(move |stop| train(Source::Same(&plan), next, &progress, stop));
        if let Screen::Ready(v) = std::mem::replace(&mut self.run, job) {
            self.previous = Some(v);
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, row: Rect, area: Rect) -> bool {
        if let Some(list) = &mut self.changes
            && let Screen::Ready(v) = &mut self.run
        {
            if let Some(answer) = list.show(ui, row, area) {
                if let Some(hand) = answer {
                    self.spot.pair = hand;
                    v.spot.pair = hand;
                }
                self.changes = None;
                ui.ctx().request_discard("Read the selected hand");
            }
            return false;
        }
        if self.reading
            && let Screen::Ready(v) = &self.run
        {
            if guide::compare(ui, row) {
                self.changes = Some(changes::List::new(v));
                ui.ctx().request_discard("Compare the hands in this range");
            } else if guide::show(ui, row, area, v) {
                self.reading = false;
                ui.ctx().request_discard("Restore both figures");
            }
            return false;
        }
        if self.history {
            let mid = area.center().x;
            if self.prior.show(
                ui,
                row,
                area.with_max_x(mid - 7.),
                area.with_min_x(mid + 7.),
            ) {
                self.history = false;
                ui.ctx().request_discard("Restore the turn study");
            }
            return false;
        }
        if let Some(walk) = &mut self.walk {
            if walk.show(ui, row, area) {
                self.walk = None;
                ui.ctx().request_discard("Return to the turn comparison");
            }
            return false;
        }
        if let Some(grid) = &mut self.hands
            && let Screen::Ready(view) = &mut self.run
        {
            if let Some(selection) = grid.show(ui, row, area, &view.spot.board, &view.both.start) {
                if let Some(pair) = selection {
                    self.spot.pair = pair;
                    view.spot.pair = pair;
                }
                self.hands = None;
                ui.ctx().request_discard("Show this hand in both games");
            }
            return false;
        }
        if let Some(draft) = &mut self.draft {
            if let Some(apply) = draft.show(ui, row, area, self.spot.bet) {
                let selected = self.draft.take().unwrap();
                if apply {
                    self.restart(selected)
                }
                ui.ctx().request_discard("Close river options");
            }
            return false;
        }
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
            let Config { rounds, .. } = self.spot.config;
            let n = self.progress.load(Ordering::Relaxed);
            let r = Rect::from_center_size(area.center(), vec2(480., 204.));
            let status = if n == 0 && self.previous.is_some() {
                "Reusing the same hands and cards".into()
            } else if n == 0 {
                "Preparing the six ranges".into()
            } else if n <= rounds {
                format!("With river bets   ·   {n} of {rounds} rounds")
            } else {
                format!("No river bets   ·   {} of {rounds} rounds", n - rounds)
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
                line.with_max_x(line.left() + line.width() * n as f32 / (2 * rounds) as f32),
                4,
                MINT,
            );
            let method = self.spot.config.name();
            label(
                ui,
                r.min + vec2(0., 190.),
                format!("Eight workers   ·   {method}   ·   Earlier choices stay fixed"),
                14.,
                MUTED,
            );
            readout(ui, r, "joint progress", || {
                format!("Comparing river bets. {status}. Eight workers. {method}.")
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
            Screen::Ready(view) => {
                self.previous = None;
                let r = rect(row.right() - 318., row.top(), 146., row.height());
                if button(ui, r, "River options", Some(BLUE)) || key(ui, Key::R) {
                    self.draft = Some(view.spot.config);
                    ui.ctx().request_discard("Edit river options");
                    return false;
                }
                if button(
                    ui,
                    rect(row.right() - 468., row.top(), 140., row.height()),
                    "Choose hand",
                    None,
                ) || key(ui, Key::G)
                {
                    self.hands = Some(Box::new(hands::GridView::new(
                        &view.both.start,
                        view.spot.pair,
                        view.spot.bet,
                    )));
                    ui.ctx().request_discard("Explore the other hands");
                    return false;
                }
                if button(
                    ui,
                    rect(row.right() - 626., row.top(), 148., row.height()),
                    "Follow bets",
                    Some(MINT),
                ) || key(ui, Key::F)
                {
                    self.walk = Some(Box::new(walk::Walk::new(view)));
                    ui.ctx().request_discard("Follow the betting");
                    return false;
                }
                let [history, guide] = view.show(ui, row, area);
                if guide || key(ui, Key::I) {
                    self.reading = true;
                    ui.ctx().request_discard("Explain the estimates");
                } else if history || key(ui, Key::H) {
                    self.prior.reopen(view.spot.pair);
                    self.history = true;
                    ui.ctx().request_discard("Review the preflop and flop bets");
                }
            }
            Screen::Error(message) => {
                panel(ui, area);
                heading(ui, area.min + vec2(25., 42.), "Turn and river", 21., TEXT);
                label(ui, area.min + vec2(25., 89.), &message, 15., CORAL);
                readout(ui, area, "turn error", || message.clone());
                if self.previous.is_some()
                    && button(
                        ui,
                        rect(area.left() + 25., area.top() + 126., 212., 45.),
                        "Keep earlier result",
                        Some(MINT),
                    )
                {
                    let previous = self.previous.take().unwrap();
                    self.spot = previous.spot;
                    self.run = Screen::Ready(previous);
                    ui.ctx().request_discard("Keep the earlier result");
                }
            }
            _ => {}
        }
        false
    }
}
