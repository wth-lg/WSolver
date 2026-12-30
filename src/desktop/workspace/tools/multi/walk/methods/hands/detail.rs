//! Both mixes and one-move prices on the same two private cards.
use super::*;

pub(super) enum Go {
    Stay,
    List,
    Hand(usize),
}

pub(super) fn show(ui: &Ui, r: Rect, c: &Comparison, node: Node<'_>, page: &Page, i: usize) -> Go {
    let (x, y, w) = (r.left(), r.top(), r.width());
    let count = page.rows.len();
    let row = &page.rows[i];
    let pressed = |k| {
        ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|v| v.consume_key(Modifiers::NONE, k))
    };
    if button(
        ui,
        rect(r.right() - 134., y, 134., 39.),
        "Back to hands",
        None,
    ) || escape(ui)
    {
        return Go::List;
    }
    if i > 0
        && (button(
            ui,
            rect(r.right() - 393., y, 118., 39.),
            "Previous hand",
            None,
        ) || pressed(Key::ArrowLeft))
    {
        return Go::Hand(i - 1);
    }
    if i + 1 < count
        && (button(
            ui,
            rect(r.right() - 265., y, 121., 39.),
            "Next hand",
            Some(BLUE),
        ) || pressed(Key::ArrowRight))
    {
        return Go::Hand(i + 1);
    }
    let runs = c.trials();
    let seat = format!("Seat {}", runs[0].analysis.decision.seat + 1);
    heading(ui, pos2(x, y + 21.), &seat, 19., TEXT);
    label(ui, pos2(x + 181., y + 21.), "Board", 15., MUTED);
    for (cards, offset) in [(&row.cards[..], 75.), (c.board(), 238.)] {
        for (j, &v) in cards.iter().enumerate() {
            card(ui, rect(x + offset + j as f32 * 38., y, 32., 44.), v);
        }
    }
    let pos = format!("{} of {count}", i + 1);
    right(ui, pos2(r.right() - 410., y + 21.), &pos, 15., MUTED);
    let [a, b] = runs.each_ref().map(|v| v.name);
    let note = format!(
        "Net is your average result in bb from the start if you take that move once, then follow the same strategy. Shift shows how often you play it in {b} minus {a}, in percentage points."
    );
    let hint = rect(x, y + 58., w, 43.);
    paragraph(ui, hint, &note, MUTED);
    readout(ui, hint, "compare private cards", || {
        format!(
            "{seat}. {}. Board {}. {pos}. {note}",
            card_names(&row.cards),
            card_names(c.board())
        )
    });
    let edge = |f: f32| x + f * w;
    let colors = [MINT, BLUE];
    let left = [0.216, 0.531];
    let top = y + 142.;
    heading(ui, pos2(x + 13., top - 21.), "Move", 15., MUTED);
    for (k, t) in runs.iter().enumerate() {
        right(
            ui,
            pos2(edge(left[k] + 0.142), top - 21.),
            t.name,
            16.,
            colors[k],
        );
        right(
            ui,
            pos2(edge(left[k] + 0.284), top - 21.),
            "Net (bb)",
            14.,
            MUTED,
        );
    }
    right(
        ui,
        pos2(r.right() - 13., top - 21.),
        "Shift (pts)",
        14.,
        MUTED,
    );
    let h = ((r.bottom() - top - 97.) / node.choices().len() as f32).min(80.);
    let hands = runs
        .each_ref()
        .map(|t| &t.analysis.decision.hands[row.index]);
    for (j, (act, child)) in node.choices().enumerate() {
        let band = rect(x, top + j as f32 * h, w, h - 4.);
        ui.painter().rect_filled(band, 8, WELL);
        let name = decision::name(act, node, child);
        let fixed = hands[0].lock.and_then(|m| m.shares().nth(j).flatten());
        let banned = fixed == Some(0);
        deal::fit(
            ui,
            band.shrink2(vec2(13., 0.)).with_max_x(edge(left[0]) - 7.),
            &name,
            15.,
            if banned { MUTED } else { TEXT },
        );
        let mut line = name;
        let mid = band.center().y;
        for (k, t) in runs.iter().enumerate() {
            let p = hands[k].policy[j];
            let rate = match fixed {
                Some(0) => "Locked out".into(),
                Some(bp) => format!("Fixed {}%", f64::from(bp) / 100.),
                None => frequency(p),
            };
            let to = edge(left[k] + 0.142);
            let net = if banned {
                "—".into()
            } else {
                // Membership in the shared list requires prices in both trials.
                signed(t.analysis.prices[row.index].as_ref().unwrap().after[j])
            };
            let bar = fixed.is_none();
            right(
                ui,
                pos2(to, mid - if bar { 4. } else { 0. }),
                &rate,
                15.,
                colors[k],
            );
            right(ui, pos2(edge(left[k] + 0.284), mid), &net, 15., TEXT);
            if bar {
                let track = rect(edge(left[k]), mid + 9., w * 0.142, 4.);
                ui.painter().rect_filled(track, 2, LINE);
                if p > 0. {
                    ui.painter().rect_filled(
                        track.with_max_x(track.left() + track.width() * p as f32),
                        2,
                        colors[k],
                    );
                }
            }
            line.push_str(&format!(". {} {rate}", t.name));
            if !banned {
                line.push_str(&format!(". Net {net} bb"));
            }
        }
        let shift = (hands[1].policy[j] - hands[0].policy[j]) * 100.;
        let shift = if shift == 0. {
            "0".into()
        } else if shift.abs() < 0.0005 {
            "≈ 0".into()
        } else {
            format!("{shift:+.3}")
        };
        right(ui, pos2(r.right() - 13., mid), &shift, 15., TEXT);
        readout(ui, band, ("paired move", j), || {
            format!("{line}. Shift {shift} points.")
        });
    }
    let base = top + h * node.choices().len() as f32 + 10.;
    let ok = runs.iter().all(|v| v.stop == Stop::Target);
    let status = if ok {
        "Both met the goal"
    } else {
        "Check accuracy first"
    };
    let moved = frequency(row.change.distance);
    let title = format!("Switch only this hand   ·   Play change {moved}");
    heading(ui, pos2(x, base + 12.), &title, 17., TEXT);
    right(
        ui,
        pos2(r.right(), base + 12.),
        status,
        15.,
        if ok { MUTED } else { GOLD },
    );
    readout(ui, rect(x, base, w, 24.), "hand switch", || {
        format!("{title}. {status}.")
    });
    for (k, v) in row.change.delta.iter().enumerate() {
        let from = runs[k].name;
        let to = runs[1 - k].name;
        let band = rect(
            x + k as f32 * (w + 12.) * 0.5,
            base + 35.,
            (w - 12.) * 0.5,
            44.,
        );
        ui.painter().rect_filled(band, 8, WELL);
        let title = format!("In {from}, copy {to}");
        let value = format!("{} bb", signed(*v));
        label(ui, band.left_center() + vec2(13., 0.), &title, 15., TEXT);
        right(
            ui,
            band.right_center() - vec2(13., 0.),
            &value,
            16.,
            colors[k],
        );
        readout(ui, band, ("one switch", k), || {
            format!("{title}. Change {value}.")
        });
    }
    Go::Stay
}
