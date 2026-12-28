use super::*;
use wsolver::navigation::{Kind, Next};

pub(super) fn show(ui: &Ui, r: Rect, session: &mut Session) -> Option<usize> {
    let node = &session.study.decisions[session.node];
    let native = &session.study.solved.tree().decisions()[session.node];
    let focused = session.focused(ui);
    let x = r.left() + if focused { 122. } else { 0. };
    let y = r.top();
    let call = node.actions.iter().find(|a| a.kind == Kind::Call);
    let amounts = if !session.show_table {
        let mut amounts = node.amounts();
        if focused && let Some(call) = call {
            amounts.push_str(&format!("   ·   {} bb to call", display_chips(call.amount)));
        }
        amounts
    } else if let Some(call) = call {
        let prefix = if call.amount == node.behind {
            "All-in · "
        } else {
            ""
        };
        format!("{prefix}{} bb to call", display_chips(call.amount))
    } else {
        let cue = if node.actions.len() == 1 {
            "Check for free"
        } else if node.actions.iter().any(|a| a.kind == Kind::Bet) {
            "Check or bet"
        } else {
            "Check or go all-in"
        };
        if node.path.is_empty() {
            cue.into()
        } else {
            format!("Checked to you · {cue}")
        }
    };
    let (font, color) = if session.show_table {
        (bold(16.), MINT)
    } else {
        (FontId::proportional(13.), MUTED)
    };
    let width = ui
        .painter()
        .layout_no_wrap(amounts.clone(), font.clone(), color)
        .size()
        .x;
    let seat = if width + 198. > r.right() - x {
        ["OOP", "IP"][native.player]
    } else {
        node.position
    };
    heading(ui, pos2(x, y + 13.), format!("{seat} to act"), 18., TEXT);
    ui.painter().text(
        pos2(r.right(), y + 13.),
        Align2::RIGHT_CENTER,
        amounts,
        font,
        color,
    );

    let start = ["Flop start", "Turn start", "River start"][session.study.board.len() - 3];
    if let Some(index) = trail(ui, rect(x, y + 31., r.right() - x - 76., 28.), start, node) {
        return Some(index);
    }

    let buttons = r.with_min_y(y + if focused { 64. } else { 69. });
    for choice in &native.choices {
        let i = choice.column;
        let area = action_slot(
            buttons,
            i,
            native.choices.len(),
            if focused { 40. } else { 44. },
            6.,
            focused,
        );
        let a = &node.actions[i];
        let (name, color) = action_label(node, i);
        let outcome = match choice.next {
            Next::Decision(child) if session.study.decisions[child].hands.is_empty() => {
                "No live hands".into()
            }
            Next::Decision(child) => {
                if follow(ui, area, &name, color, child) {
                    focus_after_key(ui, ("step", session.node));
                    return Some(child);
                }
                continue;
            }
            Next::Fold => format!("{} wins", ["IP", "OOP"][native.player]),
            Next::Showdown => format!("Showdown  ·  {} bb", display_chips(node.pot + a.amount)),
            Next::Deal { pot, stack } => {
                let street = if session.study.board.len() == 3 {
                    "turn"
                } else {
                    "river"
                };
                let caption = format!("Deal {street}  ·  {} bb", display_chips(pot));
                let pressed = link(ui, area, color, ("deal", session.node, i))
                    .on_hover_text(format!("Follow {name} and choose the {street} card"));
                pressed.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("{name}, {caption}"))
                });
                for (text, dy, size, ink) in [(&name, -9., 14., color), (&caption, 9., 12., TEXT)] {
                    ui.painter().text(
                        area.center() + vec2(-6., dy),
                        Align2::CENTER_CENTER,
                        text,
                        fit(ui, text, size, area.width() - 26.),
                        ink,
                    );
                }
                if pressed.clicked() {
                    let mut line = native.line.clone();
                    line.push(choice.key.clone());
                    let closing = format!("{} {name}", ["OOP", "IP"][native.player]);
                    session.picker = Some(deal::Picker::new(line, node, closing, pot, stack));
                }
                continue;
            }
        };
        ui.painter().rect_filled(area, 8, WELL);
        ui.painter().text(
            area.center() - vec2(0., 9.),
            Align2::CENTER_CENTER,
            &name,
            fit(ui, &name, 14., area.width() - 8.),
            color,
        );
        ui.interact(area, ui.make_persistent_id(("outcome", i)), Sense::hover())
            .on_hover_text(format!("{name} · {outcome}. No further decision to open."));
        let outcome_font = fit(ui, &outcome, 12., area.width() - 6.);
        let outcome = if outcome_font.size < 10.5 {
            outcome.replace("Showdown", "Final")
        } else {
            outcome
        };
        ui.painter().text(
            area.center() + vec2(0., 9.),
            Align2::CENTER_CENTER,
            &outcome,
            fit(ui, &outcome, 12., area.width() - 6.),
            MUTED,
        );
    }
    None
}

pub(super) fn action_label(node: &Decision, i: usize) -> (String, Color32) {
    let a = &node.actions[i];
    let (mut name, color) = action(a, i);
    if a.kind == Kind::Raise {
        name = format!("Raise to {} bb", display_chips(a.amount));
    } else if !matches!(a.kind, Kind::Check | Kind::Fold) {
        name.push_str(" bb");
    }

    (name, color)
}

fn trail<'a>(ui: &Ui, r: Rect, start: &'a str, node: &'a Decision) -> Option<usize> {
    let steps = std::iter::once((0, start)).chain(node.path.iter().map(|(i, s)| (*i, s.as_str())));
    let width = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.into(), bold(14.), TEXT)
            .size()
            .x
    };
    let compact = steps.clone().map(|(_, name)| width(name)).sum::<f32>()
        + 38. * node.path.len() as f32
        > r.width();
    let short = |name: &'a str| {
        if !compact {
            name
        } else if name == start {
            "Start"
        } else {
            name.split_once(' ').map_or(name, |(_, action)| action)
        }
    };
    let gap = if compact { 12. } else { 20. };
    let total = steps
        .clone()
        .map(|(_, name)| width(short(name)))
        .sum::<f32>()
        + (gap + 18.) * node.path.len() as f32;
    let scale = (r.width() / total).min(1.);
    let mut left = r.left();
    for (depth, (index, name)) in steps.clone().enumerate() {
        let text = short(name);
        if index != 0 {
            label(ui, pos2(left + 2., r.center().y), "›", 16., MUTED);
            left += gap * scale;
        }
        let Some((next, _)) = node.path.get(depth) else {
            heading(ui, pos2(left, r.center().y), text, 14. * scale, MINT);
            break;
        };
        let area = rect(left, r.top(), (width(text) + 18.) * scale, r.height());
        let response = hit(ui, area, ("step", index));
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        let hot = response.hovered() || response.has_focus();
        ui.painter().rect_filled(area, 8, rgb(34, 44, 60));
        outline(ui, area, 8, if hot { MUTED } else { LINE });
        ui.painter().text(
            area.center(),
            Align2::CENTER_CENTER,
            text,
            bold(14. * scale),
            TEXT,
        );
        if response.clicked() {
            focus_after_key(ui, ("follow", *next));
            return Some(index);
        }
        left = area.right();
    }
    if compact {
        let full = steps
            .map(|(_, name)| name)
            .collect::<Vec<_>>()
            .join("  ›  ");
        ui.interact(r, ui.make_persistent_id("full path"), Sense::hover())
            .on_hover_text(full);
    }
    None
}

// The activated control disappears. Focus its reverse action on the next frame.
fn focus_after_key(ui: &Ui, target: impl AsIdSalt) {
    if ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space)) {
        let id = ui.make_persistent_id(target);
        ui.memory_mut(|m| m.request_focus(id));
    }
}

fn link(
    ui: &Ui,
    area: Rect,
    color: Color32,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> Response {
    let pressed = hit(ui, area, id);
    let hot = pressed.hovered() || pressed.has_focus();
    ui.painter().rect_filled(
        area,
        8,
        PANEL.lerp_to_gamma(color, if hot { 0.23 } else { 0.105 }),
    );
    outline(
        ui,
        area,
        8,
        if hot {
            color
        } else {
            PANEL.lerp_to_gamma(color, 0.54)
        },
    );
    label(ui, area.right_center() - vec2(15., 1.), "›", 22., color);
    pressed
}

fn follow(ui: &Ui, area: Rect, name: &str, color: Color32, child: usize) -> bool {
    let pressed = link(ui, area, color, ("follow", child))
        .on_hover_text(format!("Follow {name} to the next decision"));
    pressed.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let mut text = name.to_owned();
    if fit(ui, name, 15., area.width() - 24.).size < 12.
        && let Some(n) = name.find(|c: char| c.is_ascii_digit())
    {
        text = format!("{}\n{}", name[..n].trim_end(), &name[n..]);
    }
    ui.painter().text(
        area.center() - vec2(6., 0.),
        Align2::CENTER_CENTER,
        &text,
        fit(ui, &text, 15., area.width() - 24.),
        color,
    );
    pressed.clicked()
}
