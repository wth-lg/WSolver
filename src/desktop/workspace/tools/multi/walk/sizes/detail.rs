//! One fresh game beside its independently trained reference.
use super::*;
use retrain::delta;
use wsolver::three::physical::sizing::{Comparison, Trial};

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    step: &Step,
    node: Node<'_>,
    c: &Comparison,
    i: usize,
    menu: &Menu,
) -> Exit {
    let main = r.with_max_x(r.center().x - 7.);
    let side = r.with_min_x(r.center().x + 7.);
    panel(ui, main);
    panel(ui, side);
    let l = main.shrink(18.);
    let r = side.shrink(18.);
    if button(
        ui,
        rect(r.right() - 147., r.top(), 147., 38.),
        "Back to results",
        None,
    ) || (ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
    {
        return Exit::Back;
    }
    let row = &c.rows[i];
    let reference = &c.reference;
    let title = if row.sizes.is_empty() {
        if c.actions.contains(&Action::Check) {
            "Check only".into()
        } else {
            "Fold or call".into()
        }
    } else {
        format!("Keep {} bb", list(&row.sizes))
    };
    deal::fit(
        ui,
        rect(l.left(), l.top(), l.width() - 183., 42.),
        &title,
        22.,
        TEXT,
    );
    for (j, &v) in step.board.iter().rev().enumerate() {
        card(
            ui,
            rect(l.right() - 29. - j as f32 * 35., l.top(), 29., 41.),
            v,
        );
    }
    let context = match step.id {
        0 => format!("Seat {} to act   ·   Start of hand", c.seat + 1),
        _ if step.label.starts_with("Dealt ") => {
            format!("Seat {} to act   ·   New card", c.seat + 1)
        }
        _ => format!("Seat {} after {}", c.seat + 1, step.label),
    };
    deal::fit(
        ui,
        rect(l.left(), l.top() + 51., l.width(), 22.),
        &context,
        14.,
        BLUE,
    );
    readout(ui, l.with_max_y(l.top() + 75.), "adapted sizes", || {
        format!("{title}. {context}. Board {}", card_names(&step.board))
    });
    let pos = |f: f32, y: f32| pos2(l.left() + f * l.width(), l.top() + y);
    heading(ui, pos(0., 103.), "Return from the start (bb)", 17., TEXT);
    for (x, t) in [(0.45, "Original"), (0.72, "New"), (0.978, "Change")] {
        right(ui, pos(x, 134.), t, 14., MUTED);
    }
    for seat in 0..3 {
        let y = 164. + seat as f32 * 39.;
        let line = rect(l.left(), l.top() + y - 17., l.width(), 35.);
        let focus = seat == c.seat;
        ui.painter()
            .rect_filled(line, 7, if focus { rgb(24, 57, 61) } else { WELL });
        let before = reference.kept.values[seat].policy;
        let now = row.kept.values[seat].policy;
        let (a, b, d) = (value(before), value(now), delta(now - before));
        let name = format!("Seat {}", seat + 1);
        heading(
            ui,
            pos(0.02, y),
            &name,
            15.,
            if focus { MINT } else { TEXT },
        );
        for (x, t) in [(0.45, &a), (0.72, &b), (0.978, &d)] {
            right(ui, pos(x, y), t, 15., TEXT);
        }
        readout(ui, line, ("adapted seat", seat), || {
            format!("{name} from the start. Original {a} bb. New {b} bb. Change {d} bb.")
        });
    }
    heading(ui, pos(0., 292.), "Solve quality", 17., TEXT);
    for (j, (name, t)) in [("Original", reference), ("New", row)]
        .into_iter()
        .enumerate()
    {
        let y = 324. + j as f32 * 54.;
        let status = match t.stop {
            Stop::Target => "target reached",
            Stop::Rounds => "round limit",
            Stop::Time => "time limit",
        };
        let result = format!(
            "{name}   ·   {status}   ·   Max gain {} bb",
            value(t.largest_gain())
        );
        let threads = if t.workers == 1 {
            "1 thread".into()
        } else {
            format!("{} threads", t.workers)
        };
        let resources = format!(
            "Kept round {} of {}   ·   {threads}   ·   {:.1} MiB peak estimate",
            t.kept.round,
            t.last.round,
            t.peak_bytes as f64 / 1048576.
        );
        let line = rect(l.left(), l.top() + y - 12., l.width(), 23.);
        deal::fit(
            ui,
            line,
            &result,
            14.,
            if t.stop == Stop::Target { MINT } else { GOLD },
        );
        deal::fit(ui, line.translate(vec2(0., 21.)), &resources, 13., MUTED);
        readout(
            ui,
            line.expand2(vec2(0., 10.)),
            ("solve quality", j),
            || format!("{result}. {resources}"),
        );
    }
    let note = "Each seat can adapt from the start. Max gain uses the moves allowed in that game. A small gain doesn’t guarantee equilibrium.";
    let foot = l.with_min_y(l.top() + 426.);
    paragraph(ui, foot, note, MUTED);
    readout(ui, foot, "scope", || note.into());
    decision_values(ui, r, node, c, row);
    let footer = r.with_min_y(r.bottom() - 43.);
    let area = footer.with_max_x(r.right() - 185.);
    let tip = "Check the new lock before changing the study.";
    paragraph(ui, area, tip, MUTED);
    readout(ui, area, "review tip", || tip.into());
    if button(
        ui,
        footer.with_min_x(r.right() - 174.),
        "Review setup",
        Some(MINT),
    ) && let Ok(Some(rule)) = menu.restriction(&row.sizes)
    {
        return Exit::Review(rule);
    }
    Exit::Stay
}

fn decision_values(ui: &Ui, r: Rect, node: Node<'_>, c: &Comparison, row: &Trial) {
    let pos = |f: f32, y: f32| pos2(r.left() + r.width() * f, r.top() + y);
    let title = format!("Seat {} at this spot", c.seat + 1);
    heading(ui, pos(0., 19.), &title, 20., TEXT);
    readout(
        ui,
        rect(r.left(), r.top(), r.width() - 152., 38.),
        "player",
        || title.clone(),
    );
    right(ui, pos(0.679, 65.), "Original", 14., MUTED);
    right(ui, pos(0.979, 65.), "New", 14., MUTED);
    let item = |j: usize, name: &str, format: &dyn Fn(&Trial) -> String| {
        let y = 98. + j as f32 * 38.;
        let line = rect(r.left(), r.top() + y - 17., r.width(), 34.);
        if j < 2 {
            ui.painter().rect_filled(line, 7, WELL);
        }
        let a = format(&c.reference);
        let b = format(row);
        deal::fit(
            ui,
            rect(r.left() + 9., line.top(), r.width() * 0.41, line.height()),
            name,
            15.,
            if b == "Removed" { MUTED } else { TEXT },
        );
        right(ui, pos(0.679, y), &a, 15., MUTED);
        right(
            ui,
            pos(0.979, y),
            &b,
            15.,
            if b == "Removed" { GOLD } else { TEXT },
        );
        readout(ui, line, ("new decision", j), || {
            format!("{name}. Original {a}. New {b}.")
        });
    };
    item(0, "Reach on board", &|t| {
        t.reach.map_or_else(|| "No deals".into(), frequency)
    });
    item(1, "Return here (bb)", &|t| {
        t.conditional.map_or_else(|| "Unplayed".into(), value)
    });
    for (j, (a, child)) in node.choices().enumerate() {
        let name = decision::name(a, node, child);
        item(j + 2, &name, &|t| {
            if let Action::RaiseTo(v) = a
                && !t.sizes.contains(&v)
            {
                return "Removed".into();
            }
            t.rates
                .as_ref()
                .map_or_else(|| "Unplayed".into(), |p| frequency(p[j]))
        });
    }
    let text = "Reach is how often the line is played on this board. The mix of hands getting here can change.";
    let foot = r
        .with_min_y(r.top() + 94. + (c.actions.len() + 2) as f32 * 38.)
        .with_max_y(r.bottom() - 49.);
    paragraph(ui, foot, text, MUTED);
    readout(ui, foot, "why reach", || text.into());
}
