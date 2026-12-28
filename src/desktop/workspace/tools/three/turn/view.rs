use super::super::{
    lesson::table,
    report::{frequency, number},
};
use super::{
    Draft, Nav,
    data::{Page, Play, Run},
    focus, repeating,
};
use crate::desktop::{model::chips, paint::*};
use chop_solver::cards::{card_name, parse_board};
use eframe::egui::*;
use wsolver::{
    postflop::update::Schedule,
    three::{Action, Kind, Step},
};

fn note(ui: &Ui, r: Rect, s: &str, color: Color32) {
    paragraph(ui, r, s, color);
    readout(ui, r, ("note", r.top() as i32), || s.into());
}

pub(super) fn setup(ui: &Ui, area: Rect, draft: &Draft, error: Option<&str>) -> bool {
    panel(ui, area);
    let r = area.shrink(24.);
    let at = |y| r.min + vec2(0., y);
    heading(ui, at(14.), "Train turn", 24., TEXT);
    let cards = parse_board(&draft.board).unwrap_or_default();
    if cards.len() == 4 {
        readout(
            ui,
            rect(r.left(), r.top() + 53., 222., 69.),
            "turn cards",
            || card_names(&cards),
        );
    }
    for (i, c) in cards.iter().take(4).enumerate() {
        card(
            ui,
            rect(r.left() + i as f32 * 57., r.top() + 53., 50., 69.),
            *c,
        );
    }
    let hint = if cards.len() == 4 {
        "Choose Start training to follow this turn onto a river."
    } else {
        "Use four cards. Remove any river from the field or load the example below."
    };
    note(
        ui,
        rect(r.left() + 248., r.top() + 60., r.width() - 248., 62.),
        hint,
        BLUE,
    );
    note(
        ui,
        rect(r.left(), r.top() + 147., r.width(), 69.),
        "Edit a copy of your setup. Back to solver keeps the original report. Training uses one worker and a fixed round count. Each player starts eligible for the whole pot. No raises, rake or previous side pots.",
        TEXT,
    );
    if let Some(error) = error {
        note(
            ui,
            rect(r.left(), r.top() + 222., r.width(), 80.),
            error,
            CORAL,
        );
    } else {
        note(
            ui,
            rect(r.left(), r.top() + 222., r.width(), 80.),
            "Use one or two opening sizes per street, in percent of pot. Bets at 95% of the effective stack or more go all-in. The measured gains can rise or fall with training.",
            MUTED,
        );
    }
    let demo = r.with_min_y(r.bottom() - 166.);
    ui.painter().rect_filled(demo, 10, WELL);
    let b = demo.shrink(17.);
    heading(ui, b.min + vec2(0., 12.), "Try a short call", 19., TEXT);
    note(
        ui,
        b.with_min_y(b.top() + 37.),
        "Load the example, then start training. Bet 5 bb, call 2 bb with the short stack and call 5 bb. Pick a river to see who can win each pot.",
        TEXT,
    );
    button(
        ui,
        rect(b.left(), b.bottom() - 36., 182., 36.),
        "Load turn example",
        Some(BLUE),
    ) && !repeating(ui)
}

pub(super) fn browse(
    ui: &Ui,
    body: Rect,
    gap: f32,
    run: &Run,
    escape: bool,
    first: bool,
) -> Option<Nav> {
    let top = body.with_max_y(body.top() + 50.);
    panel(ui, top);
    let control = |x, w, name| {
        button(ui, rect(top.left() + x, top.top() + 8., w, 34.), name, None) && !repeating(ui)
    };
    let n = run.line.len();
    let river = run
        .line
        .iter()
        .position(|step| matches!(step, Step::River(_)));
    let name = if matches!(run.trained.schedule, Schedule::Stock) {
        "Stock"
    } else {
        "DCFR+"
    };
    let rounds = run.trained.rounds;
    let summary = format!(
        "{name}   ·   {rounds} {}   ·   1 worker   ·   Measured average",
        if rounds == 1 { "round" } else { "rounds" }
    );
    right(ui, top.right_center() - vec2(16., 0.), &summary, 15., MINT);
    readout(ui, top, "method", || summary.clone());
    if control(10., 110., "Edit turn") || escape && n == 0 {
        return Some(Nav::Edit);
    }
    if n > 0 && (control(128., 85., "Back") || escape) {
        return Some(Nav::Back(n - 1));
    }
    if n > 1 && control(221., 115., "Turn start") {
        return Some(Nav::Back(0));
    }
    if let Some(i) = river
        && control(344., 133., "Change river")
    {
        return Some(Nav::Back(i));
    }

    let area = body.with_min_y(top.bottom() + gap);
    let left = area.with_max_x(area.left() + area.width() * 0.57);
    let side = area.with_min_x(left.right() + gap);
    let split = side.top() + side.height() * 0.52;
    let page = run.page();
    ledger(ui, side.with_max_y(split), page);
    table::values(ui, side.with_min_y(split + gap), &run.trained.values);
    panel(ui, left);
    let r = left.shrink(18.);
    let at = |y| r.min + vec2(0., y);
    let reach = format!(
        "Line from turn start   ·   {}%",
        number(100. * page.probability)
    );
    let pot = format!("Gross pot   {} bb", chips(page.pot));
    let board: Vec<_> = page.board.into_iter().chain(page.river).collect();
    for (i, &c) in board.iter().enumerate() {
        card(ui, rect(r.left() + i as f32 * 49., r.top(), 43., 60.), c);
    }
    let end = |y| r.right_top() + vec2(0., y);
    right(ui, end(13.), &pot, 18., TEXT);
    right(ui, end(42.), &reach, 15., BLUE);
    readout(ui, r.with_max_y(r.top() + 64.), "board", || {
        format!("{}. {pot}. {reach}.", card_names(&board))
    });

    let (turn, river_line) = run.line.split_at(river.unwrap_or(n));
    for (i, (street, steps)) in [("Turn", turn), ("River", river_line)]
        .into_iter()
        .enumerate()
    {
        if i == 1 && river.is_none() {
            continue;
        }
        let actions = steps
            .iter()
            .filter_map(|step| match step {
                Step::Act { seat, action } => Some(format!("S{} {}", seat + 1, move_name(*action))),
                Step::River(_) => None,
            })
            .collect::<Vec<_>>()
            .join("   ·   ");
        let y = 83. + i as f32 * 25.;
        let text = format!("{street}    {actions}");
        label(ui, at(y), &text, 14., MUTED);
        readout(
            ui,
            rect(r.left(), at(y).y - 10., r.width(), 20.),
            ("history", i),
            || text.clone(),
        );
    }
    let start = if river.is_some() { 137. } else { 110. };
    let title = |s: &str| {
        heading(ui, at(start + 10.), s, 21., TEXT);
        readout(
            ui,
            rect(r.left(), at(start).y, r.width(), 24.),
            "next",
            || s.into(),
        );
    };
    if first {
        focus(ui, if n == 0 { "Edit turn" } else { "Back" });
    }
    match &page.next {
        Play::Seat(seat, choices) => {
            title(&format!("Seat {} to act", seat + 1));
            let scope = if page.probability == 0. {
                "No reach. Legal actions only."
            } else {
                "Frequency across reached hands"
            };
            right(ui, end(start + 11.), scope, 14., MUTED);
            if let Some(p) = run.river_chance() {
                let msg = format!(
                    "{} had {} chance after turn play.",
                    card_name(page.river.unwrap()),
                    frequency(p)
                );
                note(ui, r.with_min_y(r.bottom() - 36.), &msg, BLUE);
            } else {
                note(
                    ui,
                    r.with_min_y(r.bottom() - 36.),
                    "Choose an action. The percentages show how often this seat plays each move on this line.",
                    MUTED,
                );
            }
            for (i, c) in choices.iter().enumerate() {
                let y = at(start + 47. + i as f32 * 65.).y;
                let title = move_name(c.action);
                let button_rect = rect(r.left(), y, 185., 48.);
                let b = keyed_button(
                    ui,
                    button_rect,
                    &title,
                    Some(match c.action.kind {
                        Kind::Fold => CORAL,
                        Kind::Check | Kind::Call => MINT,
                        _ => GOLD,
                    }),
                    i,
                );
                let add = if c.short {
                    "Short call"
                } else if c.cost > 0. && c.cost == page.remaining[*seat] {
                    "All-in"
                } else {
                    "Add"
                };
                let cost = if c.cost == 0. {
                    "No cost".into()
                } else {
                    format!("{add}   {} bb", chips(c.cost))
                };
                let pct = c.frequency.map(frequency).unwrap_or_else(|| "—".into());
                label(
                    ui,
                    button_rect.right_center() + vec2(18., 0.),
                    &cost,
                    15.,
                    MUTED,
                );
                right(ui, pos2(r.right(), y + 24.), &pct, 17., TEXT);
                b.widget_info(|| {
                    WidgetInfo::labeled(
                        Role::Button,
                        b.enabled(),
                        format!("{title}. {cost}. {scope} {pct}"),
                    )
                });
                if b.clicked() && !repeating(ui) {
                    return Some(Nav::Follow(Step::Act {
                        seat: *seat,
                        action: c.action,
                    }));
                }
            }
        }
        Play::River(Some(deck)) => {
            title("Choose a river");
            let grid = r.with_min_y(at(start + 37.).y).with_max_y(r.bottom() - 50.);
            let pick = table::river_grid(ui, grid, None, |c| {
                if page.board.contains(&c) {
                    Err("Already on the board")
                } else if deck[c as usize] == 0. {
                    Err("Blocked on this line")
                } else {
                    Ok(deck[c as usize])
                }
            });
            note(
                ui,
                r.with_min_y(r.bottom() - 41.),
                "Chance on this line includes folded cards. Dark cards are on the board or blocked by the reached hands.",
                MUTED,
            );
            if let Some(c) = pick {
                return Some(Nav::Follow(Step::River(c)));
            }
        }
        Play::River(None) => {
            title("No river distribution");
            note(
                ui,
                r.with_min_y(at(start + 50.).y),
                "No hands reach this line. Go back and choose an action with positive frequency.",
                GOLD,
            );
        }
        Play::End => {
            let live = page.folded.iter().filter(|&&f| !f).count();
            title(if live == 1 {
                "Won by folds"
            } else {
                "Showdown"
            });
            let outcome = if live == 1 {
                "The remaining seat wins the matched pot. Any uncalled chips return separately."
            } else {
                "The best eligible hand wins each pot. Ties split it. This line follows ranges, so there is no single dealt winner."
            };
            note(ui, r.with_min_y(at(start + 54.).y), outcome, TEXT);
            if let Some((seat, amount)) = page.refund {
                let text = format!("Seat {} gets {} bb back uncalled", seat + 1, chips(amount));
                heading(ui, at(start + 142.), &text, 18., GOLD);
                readout(ui, r.with_min_y(at(start + 128.).y), "refund", || {
                    text.clone()
                });
            }
            note(
                ui,
                r.with_min_y(r.bottom() - 52.),
                "Back changes the last step. Turn start lets you try another line with this same strategy.",
                MUTED,
            );
        }
    }
    None
}

fn move_name(a: Action) -> String {
    match a.kind {
        Kind::Fold => "Fold".into(),
        Kind::Check => "Check".into(),
        Kind::Call => format!("Call {}", chips(a.amount)),
        Kind::AllIn | Kind::Bet => format!("Bet {}", chips(a.amount)),
        Kind::Raise => format!("Raise to {}", chips(a.amount)),
    }
}

fn ledger(ui: &Ui, area: Rect, page: &Page) {
    panel(ui, area);
    let r = area.shrink(16.);
    let at = |x, y| r.min + vec2(r.width() * x, r.height() * y);
    heading(ui, at(0., 0.05), "Seats   ·   bb", 17., TEXT);
    right(ui, at(0.71, 0.05), "Paid", 14., MUTED);
    right(ui, at(1., 0.05), "Behind", 14., MUTED);
    for i in 0..3 {
        let y = 0.21 + i as f32 * 0.13;
        let state = if page.folded[i] {
            "Folded"
        } else if page.remaining[i] == 0. {
            "All-in"
        } else {
            "Live"
        };
        let name = format!("Seat {}    {state}", i + 1);
        let paid = chips(page.paid[i]);
        let left = chips(page.remaining[i]);
        label(ui, at(0., y), &name, 15., TEXT);
        right(ui, at(0.71, y), &paid, 15., TEXT);
        right(ui, at(1., y), &left, 15., TEXT);
        readout(
            ui,
            rect(r.left(), at(0., y).y - 10., r.width(), 20.),
            ("seat", i),
            || format!("{name}, paid {paid} bb, {left} bb behind."),
        );
    }
    ui.painter()
        .hline(r.x_range(), at(0., 0.58).y, Stroke::new(1., LINE));
    if matches!(page.next, Play::Seat(..)) {
        note(
            ui,
            r.with_min_y(at(0., 0.66).y),
            "Paid includes all chips added since the turn began. The gross pot includes any uncalled chips.",
            MUTED,
        );
        return;
    }
    for (i, layer) in page.layers.iter().enumerate() {
        let seats = (0..3)
            .filter(|&s| layer.eligible[s])
            .map(|s| (s + 1).to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let y = 0.68 + i as f32 * 0.13;
        let name = if i == 0 { "Main pot" } else { "Side pot" };
        let amount = format!("{name}   {} bb", chips(layer.amount));
        let owner = if !seats.contains(',') {
            format!("Seat {seats} wins")
        } else {
            format!("Eligible   ·   {seats}")
        };
        heading(
            ui,
            at(0., y),
            &amount,
            15.,
            if i == 0 { MINT } else { GOLD },
        );
        right(ui, at(1., y), &owner, 14., TEXT);
        readout(
            ui,
            rect(r.left(), at(0., y).y - 10., r.width(), 20.),
            ("pot", i),
            || format!("{amount}. Eligible seats {seats}."),
        );
    }
}
