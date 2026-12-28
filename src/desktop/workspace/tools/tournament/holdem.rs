//! Two independently trained Compact profiles on the same postflop tree.
mod inspect;
mod study;
mod view;

use super::*;
use icm::postflop::{
    Table,
    holdem::{Grid, OddTick},
};
use std::{
    sync::atomic::AtomicBool,
    thread::{self, JoinHandle},
    time::Duration,
};
use wsolver::{
    Spot, Stop, from_json,
    postflop::{ReportedOutcome, Trainer, prizes, sharing::Mode, update::Schedule},
};

const FIXED: &[u8] = br#"{
    "board":"Kc Td 7h 4s 2c",
    "oop_range":"QhQs", "ip_range":"3d3s:0.375,QcQd:0.25,KhKs:0.625",
    "pot":5.25, "stack":7.5, "river":{"bet":[100],"allin":false}, "raise_cap":0,
    "locks":[{"line":[],"strategy":{"check":1}},
             {"line":["check"],"strategy":{"bet:5.25":1}}],
    "target_exploitability":0.0001, "max_iterations":20000
}"#;

struct Comparison {
    stacks: Vec<u32>,
    paid: Vec<u32>,
    chips: ReportedOutcome,
    awards: prizes::Outcome,
}

fn compare(fixed: Option<OddTick>) -> Result<Comparison, String> {
    let (mut spot, stacks, paid, ticks_per_bb) = if fixed.is_some() {
        (from_json(FIXED)?, [38, 43, 24], [8, 9, 4], 4)
    } else {
        let mut demo: Spot = from_json(wsolver::DEMO.as_bytes())?;
        demo.target_exploitability = 0.0001;
        (demo, [35, 40, 20], [5, 5, 0], 1)
    };
    let grid = Grid {
        ticks_per_bb,
        odd_tick: fixed.unwrap_or(OddTick::Oop),
    };
    spot.threads = 1;
    spot.max_seconds = Some(2.);
    spot.max_memory_mb = 4;
    let options = prizes::Options {
        method: Schedule::Stock.into(),
        sharing: Mode::Physical,
        target: 0.00001,
    };
    train(
        spot,
        stacks.into(),
        paid.into(),
        &[60., 40.],
        grid,
        options,
        &AtomicBool::new(false),
    )
}

fn train(
    spot: Spot,
    stacks: Vec<u32>,
    paid: Vec<u32>,
    payouts: &[f64],
    grid: Grid,
    options: prizes::Options,
    cancel: &AtomicBool,
) -> Result<Comparison, String> {
    let table = Table::new(&stacks, &paid, payouts)?;
    // Price first so a mismatched pot, stack or later bet fails before any training.
    let awards = prizes::solve(spot.clone(), &table, grid, options, cancel, |_| {})?;
    let chips = match options.sharing {
        Mode::Suits => Trainer::with_suit_sharing(spot, cancel),
        Mode::Physical => Trainer::new(spot, cancel),
    }?
    .run_with_reports(options.method, cancel, |_| {})?;
    Ok(Comparison {
        stacks,
        paid,
        chips,
        awards,
    })
}

struct Examples {
    fixed: [Comparison; 2],
    unlocked: Comparison,
}

type Results = Result<Box<Examples>, String>;

#[derive(Default)]
pub(super) struct Panel {
    job: Option<JoinHandle<Results>>,
    results: Option<Results>,
    unlocked: bool,
    odd: usize,
    hand: usize,
    custom: Option<Box<study::Custom>>,
}

pub(super) fn key(ui: &Ui, k: Key) -> bool {
    ui.is_enabled()
        && !ui.ctx().text_edit_focused()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| m.top_modal_layer().is_none())
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
}

fn finished<T>(
    job: &mut Option<JoinHandle<Result<T, String>>>,
    ui: &Ui,
) -> Option<Result<T, String>> {
    if !job.as_ref()?.is_finished() {
        ui.ctx().request_repaint_after(Duration::from_millis(16));
        return None;
    }
    Some(
        job.take()?
            .join()
            .unwrap_or_else(|_| Err("Comparison stopped unexpectedly.".into())),
    )
}

impl Panel {
    // The lessons are immutable. One bounded worker serves all selections and revisits.
    fn poll(&mut self, ui: &Ui) {
        if self.results.is_none() && self.job.is_none() {
            match thread::Builder::new()
                .name("Hold’em lessons".into())
                .spawn(|| {
                    Ok(Box::new(Examples {
                        fixed: [compare(Some(OddTick::Oop))?, compare(Some(OddTick::Ip))?],
                        unlocked: compare(None)?,
                    }))
                }) {
                Ok(handle) => self.job = Some(handle),
                Err(_) => self.results = Some(Err("Could not start the river comparisons.".into())),
            }
        }
        if let Some(done) = finished(&mut self.job, ui) {
            self.results = Some(done);
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, study: &Setup) {
        if let Some(custom) = &mut self.custom {
            if custom.show(ui, body, gap, study) {
                self.custom = None;
                ui.ctx().request_discard("Return to lessons");
            }
            return;
        }
        self.poll(ui);
        let x = body.left();
        let y = body.top();
        heading(ui, pos2(x + 4., y + 18.), "Chips or prizes?", 24., TEXT);
        for (open, name, k) in [
            (false, "1   Fixed bet", Key::Num1),
            (true, "2   Both adjust", Key::Num2),
        ] {
            let tab = rect(x + if open { 357. } else { 212. }, y, 137., 36.);
            if button(ui, tab, name, (self.unlocked == open).then_some(MINT)) || key(ui, k) {
                self.unlocked = open;
                ui.ctx().request_discard("Change river lesson");
            }
        }
        if button(ui, rect(x + 502., y, 120., 36.), "From Study", None) || key(ui, Key::Num3) {
            self.custom = Some(Box::new(study::Custom::new(study)));
            ui.ctx().request_discard("Copy Study");
            return;
        }
        let (prompt, choices, selected): (_, &[&str], _) = if self.unlocked {
            ("Inspect", &["Threes", "Queens", "Kings"], &mut self.hand)
        } else {
            ("ICM tie · extra tick to", &["OOP", "IP"], &mut self.odd)
        };
        let start = body.right() - 95. * choices.len() as f32;
        right(ui, pos2(start - 12., y + 18.), prompt, 15., MUTED);
        if key(ui, Key::ArrowRight) {
            *selected = (*selected + 1) % choices.len();
        } else if key(ui, Key::ArrowLeft) {
            *selected = (*selected + choices.len() - 1) % choices.len();
        }
        for (i, name) in choices.iter().enumerate() {
            let tab = rect(start + 95. * i as f32 + 5., y, 90., 36.);
            if button(ui, tab, name, (*selected == i).then_some(GOLD)) {
                *selected = i;
                ui.ctx().request_discard("Change river decision");
            }
        }
        let area = body.with_min_y(y + 36. + gap);
        match &self.results {
            Some(Ok(games)) => {
                let (game, line, cards): (_, &[&str], _) = if self.unlocked {
                    match self.hand {
                        0 => (&games.unlocked, &[], "3s3d"),
                        1 => (&games.unlocked, &["bet:10"], "QsQh"),
                        _ => (&games.unlocked, &[], "KsKh"),
                    }
                } else {
                    (&games.fixed[self.odd], &["check", "bet:5.25"], "QsQh")
                };
                if let Err(error) = game.show(ui, area, gap, line, cards) {
                    paragraph(ui, area, error, CORAL);
                }
            }
            Some(Err(message)) => {
                paragraph(ui, area.with_min_y(area.top() + 46.), message, CORAL);
                if button(ui, rect(x, area.top(), 115., 34.), "Try again", Some(MINT)) {
                    self.results = None;
                    ui.ctx().request_repaint();
                }
            }
            None => heading(
                ui,
                area.left_top() + vec2(4., 24.),
                "Training chip and prize strategies…",
                18.,
                MUTED,
            ),
        }
    }
}
