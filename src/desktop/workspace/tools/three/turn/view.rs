use super::super::{
    lesson::table,
    report::{frequency, number},
};
use super::{
    Nav,
    data::{Page, Play, Run},
    focus, repeating,
};
use crate::desktop::{model::display_chips as chips, paint::*};
use chop_solver::cards::card_name;
use eframe::egui::*;
use wsolver::{
    postflop::update::Schedule,
    three::{Action, Kind, Step},
};

pub(super) fn note(ui: &Ui, r: Rect, s: &str, color: Color32) {
    paragraph(ui, r, s, color);
    readout(ui, r, ("note", r.top() as i32), || s.into());
}

pub(super) fn browse(
    ui: &mut Ui,
    body: Rect,
    gap: f32,
    run: &Run,
    escape: bool,
    first: bool,
    error: Option<&str>,
) -> Option<Nav> {
    if escape && run.selected.is_some() {
        return Some(Nav::Hand(None));
    }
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
        "{name}   ·   {rounds} {}   ·   {}   ·   Measured average",
        if rounds == 1 { "round" } else { "rounds" },
        super::workers::count(run.workers)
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
    // Leave room for four hands without scrolling at the minimum window height.
    let split = side.top() + side.height() * if run.selected.is_some() { 0.46 } else { 0.52 };
    let page = run.page();
    ledger(ui, side.with_max_y(split), page, run.selected.is_some());
    let lower = side.with_min_y(split + gap);
    if run.selected.is_none() {
        table::values(ui, lower, &run.trained.values);
    }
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
            .join(" · ");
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
    if let Some(i) = run.selected
        && let Some(nav) = super::hand::picker(ui, lower, &page.hands, i, first)
    {
        return Some(nav);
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
    if first && run.selected.is_none() {
        focus(ui, if n == 0 { "Edit turn" } else { "Back" });
    }
    match &page.next {
        Play::Seat(seat, choices) => {
            let hand = run.selected.map(|i| &page.hands[i]);
            let prices = hand.and_then(|h| h.prices.as_ref());
            let scope = if let Some(h) = hand {
                title(&format!("Seat {}", seat + 1));
                for (j, &c) in h.cards.iter().enumerate() {
                    card(
                        ui,
                        rect(r.left() + 79. + j as f32 * 31., at(start - 10.).y, 27., 38.),
                        c,
                    );
                }
                right(
                    ui,
                    end(start + 11.) - vec2(115., 0.),
                    "Frequency",
                    14.,
                    MUTED,
                );
                right(ui, end(start + 11.), "Net EV (bb)", 14., MUTED);
                super::hand::summary(ui, r.with_min_y(r.bottom() - 66.), prices, error);
                "Hand frequency"
            } else {
                title(&format!("Seat {} to act", seat + 1));
                let scope = if page.probability == 0. {
                    "No reach. Legal actions only."
                } else {
                    "Frequency across reached hands"
                };
                right(ui, end(start + 11.), scope, 14., MUTED);
                if page.probability == 0. {
                    note(
                        ui,
                        r.with_min_y(r.bottom() - 36.),
                        "No hands reach this decision, so hand prices are unavailable.",
                        GOLD,
                    );
                } else {
                    let cue = run.river_chance().map_or_else(
                        || "Compare the moves for one exact hand.".into(),
                        |p| {
                            format!(
                                "{} had {} chance after turn play.",
                                card_name(page.river.unwrap()),
                                frequency(p)
                            )
                        },
                    );
                    note(
                        ui,
                        r.with_min_y(r.bottom() - 34.).with_max_x(r.right() - 158.),
                        &cue,
                        BLUE,
                    );
                    if button(
                        ui,
                        rect(r.right() - 146., r.bottom() - 42., 146., 40.),
                        "Hand detail",
                        Some(BLUE),
                    ) && !repeating(ui)
                    {
                        return Some(Nav::Hand(Some(0)));
                    }
                }
                scope
            };
            for (i, c) in choices.iter().enumerate() {
                let y = at(start + 47. + i as f32 * if hand.is_some() { 57. } else { 65. }).y;
                let title = move_name(c.action);
                let button_rect = rect(r.left(), y, if hand.is_some() { 134. } else { 185. }, 48.);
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
                let price = prices.map(|p| &p.actions[i]);
                let pct = if hand.is_some() {
                    price.map(|p| p.probability)
                } else {
                    c.frequency
                }
                .map(frequency)
                .unwrap_or_else(|| "—".into());
                label(
                    ui,
                    button_rect.right_center() + vec2(18., 0.),
                    &cost,
                    15.,
                    MUTED,
                );
                let mut desc = format!("{title}. {cost}. {scope} {pct}");
                let mut freq_end = pos2(r.right(), y + 24.);
                if let Some(h) = hand {
                    let ev = price
                        .map(|p| super::hand::signed(p.net))
                        .unwrap_or_else(|| "—".into());
                    right(ui, freq_end, &ev, 17., TEXT);
                    freq_end.x -= 115.;
                    desc.push_str(&format!(
                        ". Net EV {ev} bb from turn start for {}.",
                        card_names(&h.cards)
                    ));
                }
                right(ui, freq_end, &pct, 17., TEXT);
                b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), &desc));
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

pub(super) fn move_name(a: Action) -> String {
    match a.kind {
        Kind::Fold => "Fold".into(),
        Kind::Check => "Check".into(),
        Kind::Call => format!("Call {}", chips(a.amount)),
        Kind::AllIn | Kind::Bet => format!("Bet {}", chips(a.amount)),
        Kind::Raise => format!("Raise to {}", chips(a.amount)),
    }
}

fn ledger(ui: &Ui, area: Rect, page: &Page, detail: bool) {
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
            if detail {
                "Net EV counts payments and uncalled refunds from turn start. No rake or earlier side pots."
            } else {
                "Paid includes all chips added since the turn began. The gross pot includes any uncalled chips."
            },
            MUTED,
        );
        return;
    }
    for (i, layer) in page.layers.iter().enumerate() {
        let seats = (0..3)
            .filter(|&s| layer.eligible[s])
            .map(|s| (s + 1).to_string())
            .collect::<Vec<_>>();
        let y = 0.68 + i as f32 * 0.13;
        // With no raises, a single-seat turn layer is the unmatched part of the bet.
        // At showdown the refund is already separated from any uncontested side pot.
        let name = if i == 0 {
            "Main pot"
        } else if seats.len() == 1 && matches!(page.next, Play::River(_)) {
            "Uncalled"
        } else {
            "Side pot"
        };
        let amount = format!("{name}   {} bb", chips(layer.amount));
        let owner = match seats.as_slice() {
            [only] if matches!(page.next, Play::End) => format!("Seat {only} wins"),
            [only] => format!("Seat {only}"),
            _ => format!("Eligible   ·   {}", seats.join(", ")),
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
            || format!("{amount}. {owner}."),
        );
    }
}
