//! Compare two finished profiles for the same decision. A missing action has no price.
use super::*;
use chop_solver::tree::Kind;

fn same(a: &ActionValue, b: &ActionValue) -> bool {
    a.kind == b.kind && a.to_bb == b.to_bb
}

fn best(actions: &[ActionValue]) -> &ActionValue {
    actions
        .iter()
        .max_by(|a, b| a.ev_bb.total_cmp(&b.ev_bb))
        .expect("priced decision")
}

fn progress(result: &analysis::Convergence) -> String {
    let pct = result.exploitability_pct;
    let gap = if pct > 0. && pct < 0.000001 {
        "<0.000001%".into()
    } else if pct < 0.01 {
        format!("{pct:.6}%")
    } else {
        format!("{pct:.4}%")
    };
    format!("Gap {gap}   ·   {} iterations", result.iterations)
}

fn estimate(value: f32) -> String {
    if value != 0. && value.abs() < 0.00005 {
        "≈0".into()
    } else {
        format!("{:.4}", value + 0.)
    }
}

fn loss(menu: &[ActionValue], picked: &ActionValue) -> String {
    menu.iter().find(|a| same(a, picked)).map_or_else(
        || "Not offered".into(),
        |a| price_gap(best(menu).ev_bb - a.ev_bb),
    )
}

pub(super) fn show(
    ui: &mut Ui,
    r: Rect,
    q: &Question,
    starter: &Analysis,
    check: &mut refine::Check,
) -> bool {
    let p = r.min;
    let at = |x, y| p + vec2(x, y);
    if button(
        ui,
        rect(r.right() - 160., p.y, 160., 36.),
        "Back to answer",
        None,
    ) && !repeating(ui)
    {
        return true;
    }
    heading(ui, at(0., 18.), "Practice and grade", 23., TEXT);
    if check.controls(ui, r, starter) {
        return false;
    }
    let (practice, grade, goal) = match check.selected() {
        Some((practice, grade)) => (practice, grade.as_ref(), refine::GOAL),
        None => (&q.practice, starter, 0.1),
    };
    let analysis::Grade::Graded {
        actions: earlier, ..
    } = &starter.grade
    else {
        return true;
    };
    let analysis::Grade::Graded {
        actions,
        observed_index,
        ..
    } = &grade.grade
    else {
        return true;
    };
    let Some(graded) = grade.convergence.as_ref() else {
        return true;
    };
    let note = format!(
        "{:?}   ·   Same cards and ranges   ·   Native   ·   No rake   ·   Target gap {goal}% of pot",
        q.prefix.street
    );
    label(ui, at(0., 57.), &note, 15., MUTED);
    readout(ui, rect(p.x, p.y, 454., 75.), "models heading", || {
        format!("Practice and grade. {note}")
    });

    let price = q.prefix.to_call();
    let name = |a: &ActionValue| retry::action(a.kind, a.to_bb, price);
    let recorded = &actions[*observed_index];
    let picked = &q.practice.actions[q.picked.expect("answered practice")];
    let cap = grade.spot["raise_cap"].as_u64().expect("grade model");
    let mut rows: Vec<_> = practice.actions.iter().collect();
    for a in actions {
        if !rows.iter().any(|b| same(a, b)) {
            rows.push(a);
        }
    }
    let columns = [
        ("Practice", practice.actions.as_slice(), 2, MINT),
        ("Grade", actions.as_slice(), cap, BLUE),
    ];
    let x = |column: usize| p.x + 214. + 298. * column as f32;
    let left = rect(p.x, p.y + 87., 202., 98.);
    label(ui, at(0., 103.), "Highest estimated EV", 15., MUTED);
    let same_best = same(best(actions), best(&practice.actions));
    let verdict = if same_best {
        "Same top move"
    } else {
        "Different top moves"
    };
    heading(
        ui,
        at(0., 132.),
        verdict,
        17.,
        if same_best { TEXT } else { GOLD },
    );
    label(ui, at(0., 162.), "EV in big blinds", 14., MUTED);
    readout(ui, left, "verdict", || {
        format!("Highest estimated EV. {verdict}. EV in big blinds.")
    });
    for (i, (title, menu, raises, color)) in columns.iter().copied().enumerate() {
        let tile = rect(x(i), p.y + 84., 286., 98.);
        ui.painter().rect_filled(
            tile,
            10,
            if i == 0 {
                rgb(22, 59, 60)
            } else {
                rgb(30, 47, 76)
            },
        );
        let origin = tile.min + vec2(15., 0.);
        let limit = if raises == 1 { "1 raise" } else { "2 raises" };
        let rule = format!("{title}   ·   {limit} allowed");
        let top = best(menu);
        let action = name(top);
        heading(ui, origin + vec2(0., 19.), &rule, 15., color);
        fit(
            ui,
            rect(origin.x, origin.y + 31., 166., 34.),
            &action,
            18.,
            TEXT,
        );
        right(
            ui,
            tile.right_center() + vec2(-15., 0.),
            estimate(top.ev_bb),
            16.,
            color,
        );
        let detail = progress([&practice.convergence, graded][i]);
        label(ui, origin + vec2(0., 79.), &detail, 14., TEXT);
        readout(ui, tile, ("top", i), || {
            format!(
                "{rule}. Highest EV. {action} at {} bb. {detail}.",
                estimate(top.ev_bb)
            )
        });
        label(
            ui,
            pos2(tile.left() + 15., p.y + 209.),
            "Frequency",
            14.,
            MUTED,
        );
        right(ui, pos2(tile.right() - 15., p.y + 209.), "EV", 14., MUTED);
    }
    label(ui, at(0., 209.), "Action", 14., MUTED);
    let table = rect(p.x, p.y + 227., 800., 150.);
    let mut child = ui.new_child(UiBuilder::new().id_salt("model prices").max_rect(table));
    child.shrink_clip_rect(table);
    ScrollArea::vertical().show(&mut child, |ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        for (i, a) in rows.iter().enumerate() {
            let (_, row) = ui.allocate_space(vec2(798., 46.));
            if !ui.is_rect_visible(row) {
                continue;
            }
            let mark = match (same(a, picked), same(a, recorded)) {
                (true, true) => "You and recorded",
                (true, _) => "Your choice",
                (_, true) => "Recorded",
                _ => "",
            };
            let action = name(a);
            let title = rect(row.left(), row.top(), 203., row.height());
            fit(
                ui,
                title.with_max_y(row.top() + if mark.is_empty() { 46. } else { 26. }),
                &action,
                16.,
                TEXT,
            );
            label(ui, title.min + vec2(0., 35.), mark, 13., MUTED);
            readout(ui, title, ("move", i), || format!("{action}. {mark}"));
            for (column, (caption, menu, _, color)) in columns.iter().copied().enumerate() {
                let cell = rect(x(column), row.top(), 286., row.height());
                let value = menu.iter().find(|b| same(a, b));
                let high = value.is_some_and(|v| v.ev_bb == best(menu).ev_bb);
                ui.painter().rect_filled(cell, 7, WELL);
                let Some(v) = value else {
                    label(
                        ui,
                        cell.left_center() + vec2(15., 0.),
                        "Not offered",
                        15.,
                        MUTED,
                    );
                    readout(ui, cell, ("price", i, column), || {
                        format!("{caption}. {action} not offered.")
                    });
                    continue;
                };
                let pct = match v.probability * 100. {
                    t if t > 0. && t < 0.005 => "<0.01%".to_string(),
                    t if v.probability < 1. && t >= 99.995 => ">99.99%".to_string(),
                    t => format!("{t:.2}%"),
                };
                let ev = estimate(v.ev_bb);
                let center = cell.left_center() + vec2(15., 0.);
                label(ui, center, &pct, 15., TEXT);
                let track = rect(center.x + 74., center.y - 3., 74., 6.);
                ui.painter().rect_filled(track, 3, LINE);
                ui.painter().rect_filled(
                    track.with_max_x(track.left() + track.width() * v.probability),
                    3,
                    color,
                );
                right(
                    ui,
                    cell.right_center() - vec2(15., 0.),
                    &ev,
                    16.,
                    if high { color } else { TEXT },
                );
                readout(ui, cell, ("price", i, column), || {
                    format!("{caption}. {action}. Frequency {pct}. EV {ev} bb.")
                });
            }
        }
    });
    let y = p.y + 407.;
    ui.painter()
        .hline(r.x_range(), y - 19., Stroke::new(1., LINE));
    heading(ui, pos2(p.x, y), "Your EV loss", 16., TEXT);
    for (i, (caption, menu, _, color)) in columns.into_iter().enumerate() {
        let value = loss(menu, picked);
        let field = rect(x(i), y - 16., 286., 34.);
        let mut before = String::new();
        if check.selected().is_some() {
            let old = [&q.practice.actions, earlier][i];
            before = format!("Starter {}", loss(old, picked));
            label(ui, field.left_center() + vec2(15., 0.), &before, 14., MUTED);
        }
        right(ui, field.right_center() - vec2(15., 0.), &value, 16., color);
        readout(ui, field, ("picked loss", i), || {
            format!(
                "{caption}. Your EV loss for {}. {value}. {before}",
                name(picked)
            )
        });
    }
    let why = match (recorded.kind, cap) {
        (Kind::Check | Kind::Call | Kind::Fold, 1) => {
            "The grade stops after one raise. Practice allows a second raise, so a raise can face a re-raise."
        }
        _ => {
            "The grade includes recorded sizes. Practice builds its menu using only wagers before your choice."
        }
    };
    let detail = "Gap measures the whole strategy. Even with a small gap, close moves can swap places for one hand.";
    let end = rect(p.x, p.y + 443., r.width(), 95.);
    heading(ui, at(0., 457.), "What changes?", 16., TEXT);
    label(ui, at(0., 485.), why, 14., MUTED);
    label(ui, at(0., 511.), detail, 14., MUTED);
    readout(ui, end, "compare rules", || {
        format!("What changes? {why} {detail}")
    });
    false
}
