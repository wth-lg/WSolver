use super::*;

fn cards(ui: &Ui, p: Pos2, cards: &[Card], h: f32) {
    for (i, &c) in cards.iter().enumerate() {
        card(
            ui,
            rect(p.x + i as f32 * (h * 0.72 + 6.), p.y, h * 0.72, h),
            c,
        );
    }
}

fn grade(answer: &Answer) -> (&'static str, Color32) {
    match answer.grade.loss {
        0. => ("Top EV", MINT),
        loss if loss <= CLOSE => ("Close", TEXT),
        _ => ("Lower EV", GOLD),
    }
}

fn value(ui: &Ui, p: Pos2, text: &str, width: f32, color: Color32) {
    ui.painter().text(
        p,
        Align2::LEFT_CENTER,
        text,
        fit(ui, text, 16., width),
        color,
    );
}

pub(super) fn feedback(ui: &Ui, r: Rect, row: &Row, last: bool) -> bool {
    let p = r.min + vec2(0., 62.);
    let panel = r.with_min_y(p.y).with_max_y(p.y + 144.);
    ui.painter().rect_filled(panel, 14, WELL);
    heading(ui, p + vec2(20., 25.), "Board", 15., MUTED);
    cards(ui, p + vec2(20., 46.), &row.board, 76.);
    if let Some(hand) = row.cards {
        heading(ui, p + vec2(368., 25.), "Your hand", 15., MUTED);
        cards(ui, p + vec2(368., 46.), &hand, 76.);
    }
    let right_x = r.right() - 316.;
    let result = pos2(right_x + 16., p.y + 52.);
    let body = p + vec2(0., 180.);
    if let Ok(answer) = &row.result {
        let (title, color) = grade(answer);
        heading(ui, result, title, 23., color);
        let loss = format!("EV loss   {} bb", bb(answer.grade.loss.into()));
        value(ui, result + vec2(0., 38.), &loss, 280., TEXT);
        heading(ui, body, "Action", 16., MUTED);
        right(
            ui,
            pos2(right_x - 32., body.y),
            "EV from street start (bb)",
            15.,
            MUTED,
        );
        for (i, (name, ev)) in answer.values.iter().enumerate() {
            let at = body + vec2(0., 45. + i as f32 * 48.);
            let picked = row.choice.as_ref() == Some(name);
            let best = *ev == answer.grade.best_ev;
            let area = rect(at.x, at.y - 20., right_x - at.x - 18., 41.);
            ui.painter().rect_filled(area, 8, WELL);
            if picked {
                outline(ui, area, 8, color);
            }
            value(ui, at + vec2(14., 0.), name, 157., TEXT);
            if picked {
                heading(ui, at + vec2(184., 0.), "Your choice", 14., color);
            }
            if best {
                heading(ui, at + vec2(302., 0.), "Top EV", 14., MINT);
            }
            right(
                ui,
                area.right_center() - vec2(14., 0.),
                bb((*ev).into()),
                16.,
                TEXT,
            );
        }
    } else if let Err(reason) = row.result {
        heading(ui, result, "Ungraded", 23., GOLD);
        label(
            ui,
            result + vec2(0., 38.),
            "Excluded from EV loss",
            15.,
            MUTED,
        );
        paragraph(
            ui,
            rect(body.x, body.y, right_x - body.x - 35., 96.),
            reason,
            TEXT,
        );
        label(
            ui,
            body + vec2(0., 110.),
            "This attempt counts. No replacement board was drawn.",
            16.,
            MUTED,
        );
    }
    let next = rect(right_x + 16., body.y + 40., 300., 50.);
    let name = if last { "See recap" } else { "Next board" };
    let note = if last {
        "Review all five attempts."
    } else {
        "Starts one fresh solve."
    };
    centered(ui, next.center() + vec2(0., 55.), note, 14., MUTED);
    paragraph(
        ui,
        rect(next.left(), next.bottom() + 70., next.width(), 100.),
        if row.result.is_ok() {
            "EV loss is the gap between your action and the highest average value in this model. Small gaps can change with more solving."
        } else {
            "Each board uses the same Study settings. To adjust them, return to Practice and open Study."
        },
        MUTED,
    );
    // A quick failure puts Next board back under the same pointer.
    button(ui, next, name, Some(MINT))
        && !repeating(ui)
        && !ui.input(|i| {
            i.pointer.button_double_clicked(PointerButton::Primary)
                || i.pointer.button_triple_clicked(PointerButton::Primary)
        })
}

pub(super) fn recap(ui: &Ui, r: Rect, rows: &[Row], key: Option<Key>) -> bool {
    let p = r.min;
    heading(ui, p + vec2(0., 18.), "Board recap", 25., TEXT);
    let answers = rows
        .iter()
        .enumerate()
        .filter_map(|(i, row)| row.result.as_ref().ok().map(|a| (i, a)));
    let n = answers.clone().count();
    let total: f64 = answers.clone().map(|(_, a)| f64::from(a.grade.loss)).sum();
    let summary = format!(
        "{} of {COUNT} attempted   ·   {n} graded   ·   {} ungraded",
        rows.len(),
        rows.len() - n
    );
    label(ui, p + vec2(0., 56.), summary, 16., MUTED);
    let loss = if n == 0 {
        "EV loss unavailable".to_owned()
    } else {
        format!("Total EV loss   {} bb", bb(total))
    };
    right(ui, r.right_top() + vec2(0., 18.), loss, 19., TEXT);
    right(
        ui,
        r.right_top() + vec2(0., 56.),
        "Graded choices only   ·   Outside History",
        14.,
        MUTED,
    );

    let x = |f: f32| p.x + f * r.width();
    for (offset, name) in [
        (0.016, "#"),
        (0.06, "Board"),
        (0.32, "Hand"),
        (0.46, "Your choice"),
        (0.69, "Grade"),
    ] {
        heading(ui, pos2(x(offset), p.y + 102.), name, 14., MUTED);
    }
    right(
        ui,
        pos2(r.right() - 16., p.y + 102.),
        "EV loss (bb)",
        14.,
        MUTED,
    );
    let step = (r.height() - 216.) / COUNT as f32;
    for (i, row) in rows.iter().enumerate() {
        let area = rect(p.x, p.y + 124. + i as f32 * step, r.width(), step - 6.);
        let y = area.center().y;
        ui.painter().rect_filled(area, 10, WELL);
        heading(ui, pos2(x(0.016), y), i + 1, 16., MUTED);
        cards(ui, pos2(x(0.06), y - 24.), &row.board, 48.);
        if let Some(hand) = row.cards {
            cards(ui, pos2(x(0.32), y - 24.), &hand, 48.);
        }
        if let Some(choice) = &row.choice {
            value(ui, pos2(x(0.46), y), choice, r.width() * 0.21, TEXT);
        }
        match &row.result {
            Ok(a) => {
                let (title, color) = grade(a);
                heading(ui, pos2(x(0.69), y), title, 16., color);
                right(
                    ui,
                    pos2(r.right() - 16., y),
                    bb(a.grade.loss.into()),
                    16.,
                    color,
                );
            }
            Err(reason) => {
                let left = if row.choice.is_some() {
                    x(0.69)
                } else {
                    x(0.46)
                };
                heading(ui, pos2(left, y - 14.), "Ungraded", 15., GOLD);
                paragraph(
                    ui,
                    rect(left, y - 4., r.right() - left - 12., 35.),
                    reason,
                    MUTED,
                );
            }
        }
    }
    let review = answers
        .filter(|(_, a)| a.grade.loss > CLOSE)
        .min_by(|(_, a), (_, b)| b.grade.loss.total_cmp(&a.grade.loss));
    let text = match review {
        Some((i, a)) => {
            let best = a
                .values
                .iter()
                .find(|(_, ev)| *ev == a.grade.best_ev)
                .expect("Grade and actions share the same report row");
            format!(
                "Review board {} first   ·   {} had the highest EV at {} bb.",
                i + 1,
                best.0,
                bb(best.1.into())
            )
        }
        None if total > 0. => "All graded choices were within 0.01 bb of the top EV.".into(),
        None if n > 0 => "All graded choices matched the top EV.".into(),
        None => "No grades this time. Check the reasons above.".into(),
    };
    value(
        ui,
        r.left_bottom() - vec2(0., 55.),
        &text,
        r.width() - 229.,
        TEXT,
    );
    label(
        ui,
        r.left_bottom() - vec2(0., 24.),
        "Close means within 0.01 bb of the top EV. Boards can repeat.",
        14.,
        MUTED,
    );
    let back = rect(r.right() - 196., r.bottom() - 65., 196., 51.);
    key == Some(Key::Escape) || (button(ui, back, "Back to Practice", Some(MINT)) && !repeating(ui))
}
