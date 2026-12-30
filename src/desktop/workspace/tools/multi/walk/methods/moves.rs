//! Compare the move frequencies and the effect of copying one decision.
use super::*;

pub(super) fn signed(v: f64) -> String {
    if v == 0. {
        "0".into()
    } else if v.abs() < 0.00005 {
        "≈ 0".into()
    } else if v.abs() < 0.01 {
        format!("{:+.6}", v / 100.)
    } else if v > 0. {
        format!("+{}", deal::bb(v / 100.))
    } else {
        deal::bb(v / 100.)
    }
}

pub(super) enum Exit {
    Stay,
    Scores,
    Hands,
}
pub(super) fn show(
    ui: &Ui,
    r: Rect,
    gap: f32,
    step: &Step,
    node: Node<'_>,
    c: &Comparison,
) -> Exit {
    let split = r.left() + (r.width() - gap) * 0.542;
    let l = r.with_max_x(split);
    let side = r.with_min_x(split + gap);
    panel(ui, l);
    panel(ui, side);
    let (l, r) = (l.shrink(19.), side.shrink(19.));
    let runs = c.trials();
    let seat = runs[0].analysis.decision.seat + 1;
    let title = format!("Seat {seat}   ·   Action mix");
    let (x, y, w) = (l.left(), l.top(), l.width());
    heading(ui, pos2(x, y + 20.), &title, 22., TEXT);
    for (i, &v) in c.board().iter().rev().enumerate() {
        card(ui, rect(l.right() - 30. - i as f32 * 36., y, 30., 42.), v);
    }
    deal::fit(ui, rect(x, y + 50., w, 21.), &step.label, 15., MUTED);
    readout(ui, l.with_max_y(y + 72.), "action mix", || {
        format!("{title}. {}. Board {}", step.label, card_names(c.board()))
    });
    let colors = [MINT, BLUE];
    let edge = |i| {
        if i == 0 {
            x + w * 0.662
        } else {
            l.right() - 11.
        }
    };
    label(ui, pos2(x + 10., y + 98.), "Move", 14., MUTED);
    for (i, v) in runs.iter().enumerate() {
        right(ui, pos2(edge(i), y + 98.), v.name, 16., colors[i]);
    }
    let h = ((l.height() - 187.) / node.choices().len() as f32).min(85.);
    for (j, (a, child)) in node.choices().enumerate() {
        let band = rect(x, y + 117. + j as f32 * h, w, h - 5.);
        ui.painter().rect_filled(band, 7, WELL);
        let name = decision::name(a, node, child);
        deal::fit(
            ui,
            band.shrink2(vec2(10., 0.)).with_max_x(x + w * 0.37),
            &name,
            15.,
            TEXT,
        );
        let hands = &runs[0].analysis.decision.hands;
        let banned = !hands.is_empty()
            && hands
                .iter()
                .all(|h| h.lock.and_then(|m| m.shares().nth(j).flatten()) == Some(0));
        let mut text = name;
        for (i, t) in runs.iter().enumerate() {
            let rate = t.analysis.decision.rates.as_ref().map(|v| v[j]);
            let value = if banned {
                "Locked out".into()
            } else {
                rate.map_or_else(|| "Unplayed".into(), frequency)
            };
            right(ui, pos2(edge(i), band.center().y - 5.), &value, 15., TEXT);
            text.push_str(&format!(". {} {value}", t.name));
            if !banned && let Some(f) = rate {
                let track = rect(edge(i) - w * 0.264, band.center().y + 10., w * 0.264, 5.);
                ui.painter().rect_filled(track, 2, LINE);
                if f > 0. {
                    ui.painter().rect_filled(
                        track.with_max_x(track.left() + track.width() * f as f32),
                        2,
                        colors[i],
                    );
                }
            }
        }
        readout(ui, band, ("frequency", j), || text.clone());
    }
    let pass = runs.iter().all(|v| v.stop == Stop::Target);
    let note = if pass {
        "Both met the goal. Each bar runs from 0 to 100% and includes every hand reaching this point in that solve."
    } else {
        "At least one run lacks a passing accuracy check. These frequencies and changes may still shift with more rounds."
    };
    let area = l.with_min_y(l.bottom() - 52.);
    paragraph(ui, area, note, if pass { MUTED } else { GOLD });
    readout(ui, area, "action margin", || note.into());
    if button(
        ui,
        rect(r.right() - 132., r.top(), 132., 38.),
        "Back to scores",
        None,
    ) || escape(ui)
    {
        return Exit::Scores;
    }
    effects(ui, r, c)
}

fn effects(ui: &Ui, r: Rect, c: &Comparison) -> Exit {
    let (x, y, w) = (r.left(), r.top(), r.width());
    heading(ui, pos2(x, y + 20.), "What changed?", 22., TEXT);
    let change = c.changes();
    let Some((all, shared)) = change.and_then(|v| Some((v, v.shared?))) else {
        let reason = if change.is_some() {
            "The same hand never reaches this decision in both solves. There’s no shared play to copy."
        } else {
            "At least one solve never reaches this decision. Try an earlier move or another card."
        };
        let band = r.with_min_y(y + 75.);
        paragraph(ui, band, reason, MUTED);
        readout(ui, band, "no shared play", || reason.into());
        return Exit::Stay;
    };
    let h = ((r.height() - 396.) / 3.).clamp(38., 61.);
    for (i, (title, v)) in [
        ("Overall action mix", all.distance),
        ("With the same hands", shared.distance),
        ("Hand overlap", all.overlap),
    ]
    .into_iter()
    .enumerate()
    {
        let row = rect(x, y + 58. + i as f32 * h, w, h - 4.);
        ui.painter().rect_filled(row, 7, WELL);
        let name = frequency(v);
        label(ui, row.left_center() + vec2(11., 0.), title, 15., TEXT);
        right(
            ui,
            row.right_center() - vec2(11., 0.),
            &name,
            16.,
            if i == 2 { BLUE } else { MINT },
        );
        readout(ui, row, ("move difference", i), || {
            format!("{title} {name}")
        });
    }
    let top = y + 65. + 3. * h;
    let count = if shared.hands == 1 {
        "one shared hand".into()
    } else {
        format!("{} shared hands", shared.hands)
    };
    let desc = format!(
        "How much play moves between actions? First count each range as played. Then compare the {count} using the smaller weight for each."
    );
    paragraph(ui, rect(x, top, w, 65.), &desc, MUTED);
    heading(ui, pos2(x, top + 84.), "Copy one decision", 18., TEXT);
    let edge = |i| {
        if i == 0 {
            x + w * 0.716
        } else {
            r.right() - 6.
        }
    };
    label(ui, pos2(x, top + 116.), "Switch", 14., MUTED);
    right(ui, pos2(edge(0), top + 116.), "Here (bb)", 14., MUTED);
    right(ui, pos2(edge(1), top + 116.), "Overall (bb)", 14., MUTED);
    for (i, e) in shared.effects.iter().enumerate() {
        let row = rect(x, top + 132. + i as f32 * 35., w, 33.);
        let [from, to] = [c.trials()[i].name, c.trials()[1 - i].name];
        let title = format!("{from} → {to}");
        deal::fit(ui, row.with_max_x(x + w * 0.465), &title, 15., TEXT);
        for (j, value) in [e.here, e.from_start].into_iter().enumerate() {
            right(ui, pos2(edge(j), row.center().y), signed(value), 15., TEXT);
        }
        readout(ui, row, ("copy mix", i), || {
            format!(
                "In {from}, copy {to} for {} of hands here. Change here {} bb. Overall {} bb.",
                frequency(e.coverage),
                signed(e.here),
                signed(e.from_start)
            )
        });
    }
    let note = "Only shared hands change. Keep all other play fixed. Overall includes the chance of getting here.";
    paragraph(ui, rect(x, top + 214., w, 60.), note, MUTED);
    readout(ui, rect(x, top, w, 94.), "copying", || {
        format!("{desc} Copy one decision.")
    });
    readout(ui, rect(x, top + 214., w, 60.), "copy rule", || note.into());
    if button(
        ui,
        rect(x, r.bottom() - 40., w, 40.),
        "Compare hands",
        Some(MINT),
    ) {
        Exit::Hands
    } else {
        Exit::Stay
    }
}
