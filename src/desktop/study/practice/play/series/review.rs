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

fn grade(loss: f32) -> (&'static str, Color32) {
    match loss {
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

pub(super) fn retry(
    ui: &mut Ui,
    r: Rect,
    row: &Row,
    number: usize,
    picked: &mut Option<usize>,
    key: Option<Key>,
) -> bool {
    let at = r.min + vec2(0., 18.);
    heading(ui, at, format!("Retry board {number}"), 23., TEXT);
    label(
        ui,
        at + vec2(180., 0.),
        "Same decision   ·   Your recap and History stay unchanged",
        14.,
        MUTED,
    );
    let back = rect(r.right() - 156., r.top(), 156., 36.);
    if key == Some(Key::Escape) || (button(ui, back, "Back to recap", None) && !repeating(ui)) {
        return true;
    }
    let answer = row
        .result
        .as_ref()
        .expect("Only graded boards offer retries");
    if let Some(i) = *picked {
        let start = result(ui, r, row, Some(i));
        for (dy, title, index, loss) in [
            (0., "Original", answer.picked, answer.grade.loss),
            (84., "Retry", i, answer.loss(i)),
        ] {
            let at = start + vec2(0., dy);
            heading(ui, at, title, 15., MUTED);
            right(
                ui,
                pos2(r.right(), at.y),
                format!("EV loss   {} bb", bb(loss.into())),
                15.,
                TEXT,
            );
            let choice = format!("{}  ·  {}", index + 1, answer.label(index));
            value(ui, at + vec2(0., 30.), &choice, 290., TEXT);
        }
        let again = rect(start.x, start.y + 162., 300., 48.);
        if button(ui, again, "Try again", Some(MINT)) && !repeating(ui) {
            *picked = None;
            ui.ctx().request_repaint();
        }
    } else {
        let v = answer.view(row);
        let controls = table(ui, r, &v, v.history.len());
        *picked = question(ui, controls, &v, key);
        if picked.is_some() {
            ui.ctx().request_repaint();
        }
    }
    false
}

fn result(ui: &Ui, r: Rect, row: &Row, retry: Option<usize>) -> Pos2 {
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
        let pick = retry.unwrap_or(answer.picked);
        let loss = retry.map_or(answer.grade.loss, |i| answer.loss(i));
        let (title, color) = grade(loss);
        heading(ui, result, title, 23., color);
        let detail = format!("EV loss   {} bb", bb(loss.into()));
        value(ui, result + vec2(0., 38.), &detail, 280., TEXT);
        heading(ui, body, "Action", 16., MUTED);
        let mix = right_x - 218.;
        right(ui, pos2(mix, body.y), "Solver mix", 15., MUTED);
        right(
            ui,
            pos2(right_x - 32., body.y),
            "EV from street start (bb)",
            15.,
            MUTED,
        );
        for (i, action) in answer.values.iter().enumerate() {
            let at = body + vec2(0., 45. + i as f32 * 48.);
            let picked = pick == i;
            let best = action.ev == answer.grade.best_ev;
            let area = rect(at.x, at.y - 20., right_x - at.x - 18., 41.);
            ui.painter().rect_filled(area, 8, WELL);
            if picked {
                outline(ui, area, 8, color);
            }
            value(ui, at + vec2(14., 0.), &answer.label(i), 150., TEXT);
            right(ui, pos2(mix, at.y), reach(action.frequency), 16., TEXT);
            if picked {
                heading(ui, at + vec2(174., 0.), "Your choice", 14., color);
            }
            if best {
                heading(ui, at + vec2(278., 0.), "Top EV", 14., MINT);
            }
            right(
                ui,
                area.right_center() - vec2(14., 0.),
                bb(action.ev.into()),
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
    pos2(result.x, body.y)
}

pub(super) fn feedback(ui: &Ui, r: Rect, row: &Row, last: bool) -> bool {
    let start = result(ui, r, row, None);
    let next = rect(start.x, start.y + 40., 300., 50.);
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

pub(super) fn recap(ui: &Ui, r: Rect, rows: &[Row], key: Option<Key>, step: &mut Step) -> bool {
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
        (0.64, "Grade"),
    ] {
        heading(ui, pos2(x(offset), p.y + 102.), name, 14., MUTED);
    }
    right(
        ui,
        pos2(r.right() - 120., p.y + 102.),
        "EV loss (bb)",
        14.,
        MUTED,
    );
    if n > 0 {
        centered(
            ui,
            pos2(r.right() - 56., p.y + 102.),
            "Click or press",
            14.,
            MUTED,
        );
    }
    let review = answers
        .filter(|(_, a)| a.grade.loss > CLOSE)
        .min_by(|(_, a), (_, b)| b.grade.loss.total_cmp(&a.grade.loss));
    let stride = (r.height() - 216.) / COUNT as f32;
    for (i, row) in rows.iter().enumerate() {
        let area = rect(p.x, p.y + 124. + i as f32 * stride, r.width(), stride - 6.);
        let y = area.center().y;
        ui.painter().rect_filled(area, 10, WELL);
        heading(ui, pos2(x(0.016), y), i + 1, 16., MUTED);
        cards(ui, pos2(x(0.06), y - 24.), &row.board, 48.);
        if let Some(hand) = row.cards {
            cards(ui, pos2(x(0.32), y - 24.), &hand, 48.);
        }
        if let Some(choice) = &row.choice {
            value(ui, pos2(x(0.46), y), choice, r.width() * 0.17, TEXT);
        }
        match &row.result {
            Ok(a) => {
                let (title, color) = grade(a.grade.loss);
                heading(ui, pos2(x(0.64), y), title, 16., color);
                right(
                    ui,
                    pos2(r.right() - 120., y),
                    bb(a.grade.loss.into()),
                    16.,
                    color,
                );
                let area = rect(r.right() - 100., y - 19., 88., 38.);
                let accent = review.filter(|(j, _)| *j == i).map(|_| MINT);
                let shortcut = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5][i];
                if (button(ui, area, &format!("Retry {}", i + 1), accent) && !repeating(ui))
                    || key == Some(shortcut)
                {
                    *step = Step::Retry {
                        row: i,
                        picked: None,
                    };
                    ui.ctx().request_repaint();
                }
            }
            Err(reason) => {
                let left = if row.choice.is_some() {
                    x(0.64)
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
    let text = match review {
        Some((i, _)) => format!("Board {} had the largest EV loss. Try it again.", i + 1),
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
