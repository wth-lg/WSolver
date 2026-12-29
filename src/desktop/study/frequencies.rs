//! Study uses the reached distribution for the legend and one physical combo for EV.
use super::*;

pub(super) fn describe(ui: &Ui, area: Rect, key: impl AsIdSalt, text: String) {
    let response = ui.interact(area, ui.make_persistent_id(key), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    response.on_hover_text(text);
}

// Measure in display order so even a five-size menu can wrap above the footer controls.
pub(super) fn legend(ui: &Ui, r: Rect, node: &Decision) -> f32 {
    let mut items = Vec::with_capacity(node.mix.len());
    let mut offset = vec2(0., 0.);
    for (i, &mix) in node.mix.iter().enumerate() {
        let (name, color) = action(&node.actions[i], i);
        let text = format!("{name}  {}", reach(mix));
        let galley = ui.painter().layout_no_wrap(text, bold(13.), TEXT);
        let width = galley.size().x + 15.;
        if offset.x + width > r.width() {
            offset = vec2(0., offset.y + 22.);
        }
        items.push((galley, color, offset));
        offset.x += width + 16.;
    }
    let y = r.bottom() - 77. - offset.y;
    let title = "Whole range at this decision";
    let head = ui.painter().text(
        pos2(r.left(), y + 11.),
        Align2::LEFT_CENTER,
        title,
        bold(14.),
        TEXT,
    );
    let basis = "How often the acting player chooses each move, weighted by how often both players reach this decision with compatible cards.";
    describe(ui, head, "range basis", format!("{title}. {basis}"));
    let line = ui.painter().text(
        pos2(r.right(), y + 11.),
        Align2::RIGHT_CENTER,
        format!("Line reach  {}", reach(node.line_probability)),
        FontId::proportional(13.),
        MUTED,
    );
    describe(
        ui,
        line,
        "line probability",
        format!(
            "{}. Includes both players’ actions and card conflicts. Opponent’s own reach before card removal  {}",
            line_reach(node.line_probability),
            reach(node.opponent_reach)
        ),
    );
    if node.missing_ev > 0. {
        let missing = if node.missing_ev > 0.999 {
            ">99.9%".into()
        } else {
            reach(node.missing_ev)
        };
        let warning = format!("Mix hidden · {missing} of deals lack EVs and are skipped");
        let area = ui.painter().text(
            pos2(r.left(), y + 33.),
            Align2::LEFT_CENTER,
            &warning,
            FontId::proportional(13.),
            GOLD,
        );
        describe(ui, area, "missing EV", warning);
    }
    for (i, (text, color, offset)) in items.into_iter().enumerate() {
        let x = r.left() + offset.x;
        let mid = y + 33. + offset.y;
        ui.painter()
            .rect_filled(rect(x, mid - 4.5, 9., 9.), 2, color);
        let area = rect(x, mid - 10., text.size().x + 15., 20.);
        ui.painter()
            .galley(pos2(x + 15., mid - text.size().y * 0.5), text, TEXT);
        describe(
            ui,
            area,
            ("range frequency", i),
            format!(
                "Whole range at this decision. {}  {}. {basis}",
                path::action_label(node, i).0,
                reach(node.mix[i])
            ),
        );
    }
    let count = node.hands.len();
    let live = if count == 1 {
        "1 live combo".into()
    } else {
        format!("{count} live combos")
    };
    let area = ui.painter().text(
        r.right_bottom() - vec2(0., 12.),
        Align2::RIGHT_CENTER,
        &live,
        FontId::proportional(13.),
        MUTED,
    );
    describe(
        ui,
        area,
        "live count",
        format!("{live} with positive deal share and available action EVs."),
    );
    y - 3.
}

fn near_zero(ev: f32) -> bool {
    ev != 0. && f64::from(ev).abs() < 0.000005
}

fn signed(ev: f32) -> String {
    if ev == 0. {
        "0.000".into()
    } else if near_zero(ev) {
        "≈ 0".into()
    } else if ev.abs() < 0.0005 {
        format!("{ev:+.5}")
    } else {
        format!("{ev:+.3}")
    }
}

pub(super) fn hand_table(ui: &mut Ui, r: Rect, node: &Decision, hand: &Hand) -> Rect {
    let class_mix = (node.missing_ev == 0.).then(|| &node.cells[hand.cell()].mix);
    let body = r.with_min_y(r.top() + 24.);
    // Both ends of a scroll should land on complete rows.
    let count = node.actions.len() as f32;
    let visible = (body.height() / 36.).floor().max(1.);
    let scroll = count > visible;
    let height = if scroll {
        body.height() / visible
    } else {
        (body.height() / count).min(39.)
    };
    let used = height * count;
    let end = r.right() - if scroll { 12. } else { 0. };
    let mix_x = end - 69.;
    let class_x = mix_x - 66.;
    let y = r.top() + 9.;
    label(ui, pos2(r.left(), y), "Action", 13., MUTED);
    if class_mix.is_some() {
        right(ui, pos2(class_x, y), "Class mix", 13., MUTED);
    }
    right(ui, pos2(mix_x, y), "Hand mix", 13., MINT);
    right(ui, pos2(end, y), "EV (bb)", 13., MUTED);
    let scope = if class_mix.is_some() {
        format!(
            "Class averages all live {} combinations here by deal share. ",
            class(hand.cell())
        )
    } else {
        String::new()
    };
    describe(
        ui,
        r.with_max_y(body.top()),
        "hand mix basis",
        format!(
            "Selected hand, {}. {scope}Hand mix is how often these exact cards play each action. EV is the average net result in big blinds from the street start for choosing that action with these cards.",
            card_names(&hand.cards)
        ),
    );
    let draw = |ui: &Ui, rows: Rect| {
        for (i, a) in node.actions.iter().enumerate() {
            let area = rect(
                rows.left(),
                rows.top() + i as f32 * height,
                rows.width(),
                height,
            );
            let (name, color) = action(a, i);
            let x = area.left();
            let mid = area.center().y - 3.;
            let class_share = class_mix.map(|mix| reach(mix[i]));
            let limit = if let Some(value) = &class_share {
                class_x
                    - ui.painter()
                        .layout_no_wrap(value.clone(), FontId::proportional(13.), MUTED)
                        .size()
                        .x
                    - 6.
            } else {
                mix_x - 59.
            };
            let wrap = ui
                .painter()
                .layout_no_wrap(name.clone(), bold(13.), TEXT)
                .size()
                .x
                > limit - x;
            let y = if wrap { mid + 8. } else { mid };
            if wrap {
                label(ui, pos2(x, mid - 9.), &name, 13., TEXT);
            } else {
                ui.painter().text(
                    pos2(x, y),
                    Align2::LEFT_CENTER,
                    &name,
                    fit(ui, &name, 14., limit - x),
                    TEXT,
                );
            }
            let mut text = path::action_label(node, i).0.replace(" bb", " big blinds");
            if let Some(value) = class_share {
                right(ui, pos2(class_x, y), &value, 13., MUTED);
                text.push_str(&format!(". {} class {value}", class(hand.cell())));
            }
            let f = hand.frequency[i];
            let ev = hand.ev[i];
            let share = reach(f);
            ui.painter().text(
                pos2(mix_x, y),
                Align2::RIGHT_CENTER,
                &share,
                bold(14.),
                MINT,
            );
            let value = signed(ev);
            ui.painter().text(
                pos2(end, y),
                Align2::RIGHT_CENTER,
                &value,
                fit(ui, &value, 14., 64.),
                TEXT,
            );
            let track = area
                .with_min_y(area.bottom() - 5.)
                .with_max_y(area.bottom() - 2.);
            ui.painter().rect_filled(track, 2, LINE);
            ui.painter()
                .rect_filled(track.with_max_x(x + track.width() * f), 2, color);
            text.push_str(&format!(
                ". Hand mix {share}. EV {value} big blinds for these cards from the street start."
            ));
            if near_zero(ev) {
                text.push_str(&format!(
                    " Less than 0.000005 bb from zero. Solver value {ev:+.8e} bb. This value alone cannot tell you which move is better."
                ));
            }
            let sense = if scroll {
                Sense::focusable_noninteractive()
            } else {
                Sense::hover()
            };
            let row = ui.interact(area, ui.make_persistent_id(("hand action", i)), sense);
            row.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
            if row.gained_focus() {
                row.scroll_to_me(None);
            }
            if row.has_focus() {
                outline(ui, area, 4, MUTED);
            }
            row.on_hover_text(text);
        }
    };
    if scroll {
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("Study action values", &node.path, hand.cards))
                .max_rect(body),
        );
        child.shrink_clip_rect(body);
        child.spacing_mut().scroll = style::ScrollStyle::solid();
        ScrollArea::vertical().show(&mut child, |ui| {
            let (_, rows) = ui.allocate_space(vec2(end - r.left(), used));
            draw(ui, rows);
        });
    } else {
        draw(ui, body);
    }
    body.with_min_y(body.top() + used + 12.)
}
