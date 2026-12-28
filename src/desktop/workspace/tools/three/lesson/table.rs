use super::super::report::{frequency, number};
use super::{Book, View, focus, repeating};
use crate::desktop::paint::*;
use chop_solver::cards::{Card, card_name};
use eframe::egui::*;

pub(super) fn summary(ui: &Ui, area: Rect, book: &Book, gap: f32) {
    let pot = area.with_max_y(area.top() + area.height() * 0.52);
    panel(ui, pot);
    let r = pot.shrink(16.);
    let at = |x, y| r.min + vec2(r.width() * x, r.height() * y);
    heading(ui, at(0., 0.045), "Turn  ·  12 bb in the pot", 18., TEXT);
    right(ui, at(1., 0.045), "Half-pot, capped at all-in", 13., MUTED);
    for (x, title) in [
        (0., "Seat"),
        (0.16, "Hands"),
        (0.51, "Stack"),
        (0.66, "Turn"),
        (0.835, "River"),
    ] {
        label(ui, at(x, 0.2), title, 13., MUTED);
    }
    let rows = [
        ["1", "JsJh or QhQd", "16", "Bet 6", "Shove 10"],
        ["2", "AhAd", "3", "Call 3", "All-in"],
        ["3", "KcKd", "16", "Call 6", "You"],
    ];
    for (i, row) in rows.iter().enumerate() {
        for (x, cell) in [0., 0.16, 0.51, 0.66, 0.835].into_iter().zip(row) {
            label(
                ui,
                at(x, 0.32 + 0.12 * i as f32),
                cell,
                14.,
                if i == 2 { MINT } else { TEXT },
            );
        }
    }
    let main = format!("Main pot   {} bb", book.main);
    let side = format!("Side pot    {} bb", book.side);
    ui.painter()
        .hline(r.x_range(), at(0., 0.67).y, Stroke::new(1., LINE));
    heading(ui, at(0., 0.78), &main, 15., TEXT);
    right(ui, at(1., 0.78), "All three seats", 14., MUTED);
    heading(ui, at(0., 0.93), &side, 15., GOLD);
    right(
        ui,
        at(1., 0.93),
        format!("Seats 1 and 3  ·  {} bb if you call", book.called),
        14.,
        GOLD,
    );
    readout(ui, r, "pot", || {
        format!(
            "Start 12 big blinds. Half-pot capped at all-in. Seat, hands, starting stack, turn, river. {}. {main}, all three seats. {side}, seats 1 and 3, {} bb if you call.",
            rows.map(|row| row.join(", ")).join(". "),
            book.called
        )
    });

    let stats = area.with_min_y(pot.bottom() + gap);
    values(ui, stats, &book.values);
}

pub(in super::super) fn values(ui: &Ui, stats: Rect, seats: &[wsolver::three::Values; 3]) {
    panel(ui, stats);
    let r = stats.shrink(16.);
    let at = |x, y| r.min + vec2(r.width() * x, r.height() * y);
    heading(ui, at(0., 0.05), "From turn start", 17., TEXT);
    right(ui, at(0.64, 0.05), "Avg EV (bb)", 14., MUTED);
    right(ui, at(1., 0.05), "Gain (bb)", 14., MUTED);
    for (i, v) in seats.iter().enumerate() {
        let y = 0.23 + i as f32 * 0.15;
        let seat = format!("Seat {}", i + 1);
        let ev = number(v.policy);
        let gain = number(v.gain());
        label(ui, at(0., y), &seat, 15., TEXT);
        right(ui, at(0.64, y), &ev, 15., TEXT);
        right(ui, at(1., y), &gain, 15., MINT);
        readout(
            ui,
            rect(r.left(), at(0., y).y - 10., r.width(), 20.),
            ("value", i),
            || format!("{seat}, from turn start, average EV {ev} bb, gain {gain} bb."),
        );
    }
    let hint = "Gain is the most a seat could add by changing its whole strategy against both fixed opponents. More rounds can raise or lower it.";
    let notes = r.with_min_y(at(0., 0.64).y);
    paragraph(ui, notes, hint, MUTED);
    readout(ui, notes, "gain", || hint.into());
}

pub(super) fn decision(ui: &Ui, r: Rect, book: &Book, river: Card, view: View) -> Option<View> {
    let at = |x, y| r.min + vec2(r.width() * x, r.height() * y);
    heading(ui, at(0., 0.035), "Seat 3   ·   Pocket kings", 21., TEXT);
    if button(
        ui,
        rect(r.right() - 138., r.top(), 138., 34.),
        "Change river",
        None,
    ) && !repeating(ui)
    {
        focus(ui, ("river", river));
        return Some(View::Deck);
    }
    let width = ((r.width() - 78.) / 7.).min(r.height() * 0.132);
    let gap = ((r.width() - width * 7. - 30.) / 6.).min(13.);
    for (i, c) in book
        .kings
        .into_iter()
        .chain(book.board)
        .chain([river])
        .enumerate()
    {
        let x = r.left() + i as f32 * (width + gap) + if i >= 2 { 30. } else { 0. };
        let face = rect(x, at(0., 0.115).y, width, width * 1.34);
        if i == 6 {
            outline(ui, face.expand(3.), 9, MINT);
        }
        card(ui, face, c);
    }
    let row = match &book.rivers[river as usize] {
        Ok(row) => row,
        Err(reason) => {
            label(ui, at(0., 0.38), reason, 16., GOLD);
            readout(ui, r, "unavailable", || reason.to_string());
            return None;
        }
    };
    let name = card_name(river);
    let chance = format!("{name}  ·  {} before the shove", frequency(row.chance));
    let question = format!("Seat 1 shoves {} bb", row.call);
    heading(ui, at(0., 0.37), &question, 19., TEXT);
    right(ui, at(1., 0.37), &chance, 14., MUTED);
    let insight = match name.as_str() {
        "Qs" | "Qc" => "Your kings beat jacks but lose to three queens.",
        "Jc" | "Jd" => "Your kings beat queens but lose to three jacks.",
        "Qh" | "Qd" => "This queen rules out Seat 1’s queens. You beat jacks.",
        "Js" | "Jh" => "This jack rules out Seat 1’s jacks. You beat queens.",
        _ => "Your kings beat both of Seat 1’s possible hands.",
    };
    let main = "Seat 2’s aces win the main pot. You can win only the side pot.";
    label(ui, at(0., 0.45), main, 15., TEXT);
    label(ui, at(0., 0.51), insight, 15., GOLD);
    readout(ui, r, "hand", || {
        format!(
            "Seat 3, {}. Board {}, {}. {question}. {chance}. {main} {insight}",
            card_names(&book.kings),
            card_names(&book.board),
            card_names(&[river])
        )
    });
    label(ui, at(0., 0.61), "Your move", 14., MUTED);
    right(ui, at(0.64, 0.61), "Play frequency", 14., MUTED);
    right(ui, at(1., 0.61), "Turn-start EV (bb)", 14., MUTED);
    let mut next = None;
    for (i, price) in row.prices.actions.iter().enumerate() {
        let y = at(0., 0.695 + i as f32 * 0.105).y;
        let area = rect(r.left(), y - 18., 130., 36.);
        let action = if i == 0 {
            "Fold".into()
        } else {
            format!("Call {}", row.call)
        };
        let freq = frequency(price.probability);
        let ev = number(price.net);
        if view == View::Decision {
            if button(ui, area, &action, None) {
                next = Some(View::Played(i));
                focus(ui, "Try again");
            }
        } else {
            let played = view == View::Played(i);
            if played {
                ui.painter().rect_filled(area, 8, WELL);
            }
            heading(
                ui,
                area.left_center() + vec2(10., 0.),
                &action,
                16.,
                if played { MINT } else { MUTED },
            );
        }
        right(ui, pos2(at(0.64, 0.).x, y), &freq, 16., TEXT);
        right(ui, pos2(r.right(), y), &ev, 17., TEXT);
        readout(ui, area.with_max_x(r.right()), ("price", i), || {
            format!("{action}, kings play {freq}, net EV {ev} bb from turn start.")
        });
    }
    let footer = r.with_min_y(at(0., 0.88).y);
    if let View::Played(i) = view {
        let result = if i == 0 {
            format!(
                "Seat 1 wins {} bb and gets {} bb back.",
                book.side, book.returned
            )
        } else {
            format!("You contest {} bb against Seat 1.", book.called)
        };
        let difference = row.prices.actions[i].net - row.prices.actions[1 - i].net;
        let (played, other) = if i == 0 {
            ("Folded", "calling")
        } else {
            ("Called", "folding")
        };
        let sign = if difference > 0. { "+" } else { "" };
        let text = format!("{played}   ·   {sign}{} bb vs {other}", number(difference));
        heading(ui, footer.min + vec2(0., 10.), &text, 16., MINT);
        label(ui, footer.min + vec2(0., 35.), &result, 15., TEXT);
        readout(ui, footer, "outcome", || format!("{text}. {result}"));
        if button(
            ui,
            rect(r.right() - 122., footer.center().y - 18., 122., 36.),
            "Try again",
            None,
        ) && !repeating(ui)
        {
            focus(ui, "Change river");
            next = Some(View::Decision);
        }
    } else {
        let needed = frequency(f64::from(row.call) / f64::from(book.called));
        let note = format!(
            "Win the {} bb side pot {needed} of the time to cover a {} bb call.\nEV includes your 6 bb from the turn. Folding returns {} bb to Seat 1.",
            book.called, row.call, book.returned
        );
        paragraph(ui, footer, &note, MUTED);
        readout(ui, footer, "note", || note.clone());
    }
    next
}

pub(super) fn deck(ui: &Ui, r: Rect, book: &Book, selected: Card) -> Option<Card> {
    heading(ui, r.min + vec2(0., 17.), "Choose a river", 21., TEXT);
    if button(
        ui,
        rect(r.right() - 114., r.top(), 114., 34.),
        "Cancel",
        None,
    ) {
        return Some(selected);
    }
    let grid = r.with_min_y(r.top() + 82.).with_max_y(r.bottom() - 102.);
    if let Some(c) = river_grid(ui, grid, Some(selected), |c| {
        book.rivers[c as usize]
            .as_ref()
            .map(|row| row.chance)
            .map_err(|reason| *reason)
    }) {
        return Some(c);
    }
    let hint = "Try Qh. It rules out Seat 1’s queens.";
    label(ui, r.min + vec2(0., 57.), hint, 16., GOLD);
    let blocked = "Dark cards are unavailable. As 7d 5c 2h are on the board, you hold Kc Kd and Seat 2 holds Ah Ad.";
    paragraph(ui, r.with_min_y(r.bottom() - 74.), blocked, MUTED);
    readout(ui, r, "deck", || format!("{hint} {blocked}"));
    None
}

pub(in super::super) fn river_grid(
    ui: &Ui,
    r: Rect,
    selected: Option<Card>,
    chance: impl Fn(Card) -> Result<f64, &'static str>,
) -> Option<Card> {
    let step = r.width() / 13.;
    let pitch = r.height() / 4.;
    for i in 0..52 {
        let c = i as Card;
        let cell = rect(
            r.left() + (12 - i / 4) as f32 * step,
            r.top() + (i % 4) as f32 * pitch,
            step,
            pitch,
        );
        let mut face = cell.shrink2(vec2(4., 5.));
        if selected.is_none() {
            face.max.y -= 16.;
        }
        match chance(c) {
            Err(reason) => {
                ui.painter().rect_filled(face, 6, WELL);
                ui.painter().text(
                    face.center(),
                    Align2::CENTER_CENTER,
                    card_name(c),
                    bold(14.),
                    MUTED,
                );
                readout(ui, cell, ("blocked", c), || {
                    format!("{} unavailable. {reason}", card_names(&[c]))
                });
            }
            Ok(p) => {
                let response = hit(ui, cell, ("river", c));
                card(ui, face, c);
                if selected.is_none() {
                    ui.painter().text(
                        cell.center_bottom() - vec2(0., 10.),
                        Align2::CENTER_CENTER,
                        frequency(p),
                        FontId::proportional(12.),
                        MUTED,
                    );
                }
                response.widget_info(|| {
                    WidgetInfo::selected(
                        Role::Button,
                        response.enabled(),
                        Some(c) == selected,
                        format!("{} · {}", card_names(&[c]), frequency(p)),
                    )
                });
                if response.clicked() && !repeating(ui) {
                    return Some(c);
                }
                if response.has_focus() || response.hovered() || Some(c) == selected {
                    outline(
                        ui,
                        face.expand(3.),
                        8,
                        if response.has_focus() { TEXT } else { MINT },
                    );
                }
                response.on_hover_text(format!("{} · {}", card_name(c), frequency(p)));
            }
        }
    }

    None
}
