//! A fixed decision in a separate cash game. Cache only the two measured lines.
mod view;

use super::Screen;
use crate::desktop::paint::*;
use chop_solver::{
    cards::{Card, parse_board, parse_card},
    equity::combo_index,
};
use eframe::egui::{Event, Key, Modifiers, Popup, Rect, Ui, vec2};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};
use wsolver::table::{
    Action::{Call, Check, Fold, RaiseTo},
    Game, Menu,
    streets::{Postflop, Tree},
    train::marked::Plan,
};

const OPEN: &str = "Rare flop challenge";
const FLOPS: [&str; 2] = ["2c7d9h", "As7d6s"];
const BB: u32 = 2;

pub(super) struct Lesson {
    nines: [Card; 2],
    boards: [Spot; 2],
    pot: u32,
    call: u32,
    gap: f64,
    limp: [f64; 2],
}

struct Spot {
    flop: [Card; 3],
    chance: f64,
    check: f64,
    bet: [Option<f64>; 2],
    frequency: [f64; 2],
    net: [f64; 2],
    mix: f64,
    reach: f64,
}

fn solve(cancel: &AtomicBool) -> Result<Lesson, String> {
    let game = Game {
        stacks: vec![8; 2],
        button: 0,
        small_blind: 1,
        big_blind: BB,
        ante: 0,
        raises: vec![],
        allow_limps: true,
    };
    let menu = Postflop {
        flop: vec![Menu {
            to: vec![BB],
            all_in: false,
        }],
        ..Default::default()
    };
    let tree = Tree::new(&game, &menu, 32)?;
    let ranges = ["AsAd,KcKd:0.5", "AsQc:0.75,9s9d:0.5"];
    let plan = Plan::new(&tree, &ranges, &FLOPS, 1, 32, cancel)?.ok_or("Stopped")?;
    let report = plan.solve(640, 4, cancel)?.ok_or("Stopped")?.average;
    let nines = [parse_card("9s")?, parse_card("9d")?];
    let bb = combo_index(nines[0], nines[1]) as u16;
    let btn = [
        combo_index(parse_card("As")?, parse_card("Ad")?) as u16,
        combo_index(parse_card("Kc")?, parse_card("Kd")?) as u16,
    ];
    let root = tree.root();
    let limp = root.play(0, Call)?;
    let flop = limp.play(1, Check)?;
    let checked = flop.play(1, Check)?;
    let facing = checked.play(0, RaiseTo(BB))?;
    if !facing.choices().map(|(a, _)| a).eq([Fold, Call]) {
        return Err("Expected a fold or call facing the flop bet.".into());
    }
    let row = |node, combo, board| {
        report
            .rows
            .iter()
            .find(|r| r.node == node && r.key.combo == combo && r.key.flop == board)
    };
    let pre = row(limp.index(), bb, None).ok_or("Missing blind decision.")?;
    let board = |text| -> Result<Spot, String> {
        let cards: [Card; 3] = parse_board(text)?
            .try_into()
            .map_err(|_| "Expected three flop cards.")?;
        let mut key = cards;
        key.sort_unstable();
        let first = row(flop.index(), bb, Some(key)).ok_or("Missing flop decision.")?;
        let reply = row(facing.index(), bb, Some(key)).ok_or("Missing reply.")?;
        let Some(&[fold, call]) = reply.action_ev.as_deref() else {
            return Err("This bet has no price.".into());
        };
        Ok(Spot {
            flop: cards,
            chance: first.counterfactual_reach / pre.counterfactual_reach,
            check: first.strategy[0],
            bet: btn.map(|id| row(checked.index(), id, Some(key)).map(|r| r.strategy[1])),
            frequency: [reply.strategy[0], reply.strategy[1]],
            net: [fold, call].map(|v| v / f64::from(BB)),
            mix: reply.ev().unwrap() / f64::from(BB),
            reach: reply.own_reach * reply.counterfactual_reach,
        })
    };
    let complete = |combo| {
        row(root.index(), combo, None)
            .map(|r| r.strategy[1])
            .ok_or("Missing button hand.")
    };
    Ok(Lesson {
        nines,
        boards: [board(FLOPS[0])?, board(FLOPS[1])?],
        pot: facing.committed().iter().sum::<u32>() / BB,
        call: (facing.play(1, Call)?.committed()[1] - facing.committed()[1]) / BB,
        gap: report.mean_gain / f64::from(BB),
        limp: [complete(btn[0])?, complete(btn[1])?],
    })
}

// The chart and Table share the calculation, never the learner's answer.
pub(in super::super) struct Visit {
    cancel: Option<Arc<AtomicBool>>,
    pending: bool,
    answer: Option<usize>,
    other: bool,
    focus: bool,
}

impl Drop for Visit {
    fn drop(&mut self) {
        // Back to chart can discard this visit without another Table frame.
        if let Some(flag) = &self.cancel {
            flag.store(true, Relaxed);
        }
    }
}

pub(super) fn show(
    slot: &mut Option<Visit>,
    screen: &mut Screen<Lesson>,
    ui: &Ui,
    row: Rect,
    area: Rect,
    gap: f32,
) -> bool {
    let Some(visit) = slot else {
        if !button(
            ui,
            rect(row.right() - 318., row.top(), 172., 34.),
            OPEN,
            Some(BLUE),
        ) {
            return false;
        }
        *slot = Some(Visit {
            pending: true,
            focus: true,
            cancel: None,
            answer: None,
            other: false,
        });
        ui.ctx().request_discard("Open rare flop");
        return true;
    };
    // Holding Return on the entry button must never answer the question.
    let ready = ui.is_enabled()
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && !Popup::is_any_open(ui.ctx())
        && !ui.ctx().text_edit_focused()
        && ui.input(|i| {
            i.focused
                && !i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            pressed: true,
                            repeat: true,
                            ..
                        }
                    )
                })
        });
    let key = |k: Key| ready && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
    if button(
        ui,
        row.with_max_x(row.left() + 145.),
        "Back to lesson",
        None,
    ) || key(Key::Escape)
        || visit.cancel.as_ref().is_some_and(|flag| flag.load(Relaxed))
    {
        *slot = None;
        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(OPEN)));
        ui.ctx().request_discard("Resume the selected paths");
        return true;
    }
    let header = row.with_min_x(row.left() + 165.);
    let running = |s: &mut Screen<Lesson>| {
        s.running(
            ui,
            header,
            area,
            "Training the full-deck example…",
            "Measuring both players from the blinds",
        )
    };
    if visit.pending {
        // Join a cancelled visit before attaching this one to a worker.
        if matches!(screen, Screen::Running(job) if job.cancel.load(Relaxed)) && running(screen) {
            return true;
        }
        if matches!(screen, Screen::First | Screen::Error(_)) {
            *screen = Screen::launch(solve);
        }
        if let Screen::Running(job) = screen {
            visit.cancel = Some(job.cancel.clone());
        }
        visit.pending = false;
    }
    if running(screen) {
        return true;
    }
    visit.cancel = None;
    if let Screen::Ready(lesson) = screen {
        heading(ui, header.left_center(), OPEN, 19., TEXT);
        let rules = "Full deck   ·   4 bb each   ·   No rake   ·   640 rounds";
        label(ui, header.left_center() + vec2(204., 0.), rules, 15., BLUE);
        readout(ui, header, "challenge rules", || format!("{OPEN}. {rules}"));
        visit.view(ui, area, gap, lesson, ready);
    } else if let Screen::Error(error) = screen {
        paragraph(ui, area.shrink(20.), error, CORAL);
        if button(
            ui,
            header.with_min_x(header.right() - 130.),
            "Try again",
            Some(MINT),
        ) {
            visit.pending = true;
            ui.ctx().request_discard("Retry rare flop");
        }
    }
    true
}
