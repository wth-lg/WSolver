use super::*;
use wsolver::navigation::{Kind, Next};

pub(super) fn show(ui: &Ui, r: Rect, session: &Session) -> Option<usize> {
    let node = session.current();
    let native = &session.study.solved.tree().decisions()[session.node];
    let x = r.left();
    let y = r.top();
    let amounts = node.amounts();
    let width = ui
        .painter()
        .layout_no_wrap(amounts.clone(), FontId::proportional(13.), MUTED)
        .size()
        .x;
    let seat = if width + 198. > r.width() {
        ["OOP", "IP"][native.player]
    } else {
        node.position
    };
    heading(ui, pos2(x, y + 13.), format!("{seat} to act"), 18., TEXT);
    right(ui, pos2(r.right(), y + 13.), amounts, 13., MUTED);

    let start = ["Flop start", "Turn start", "River start"][session.study.board.len() - 3];
    let mut left = x;
    for (depth, (index, name)) in std::iter::once((0, start))
        .chain(node.path.iter().map(|(i, s)| (*i, s.as_str())))
        .enumerate()
    {
        if index != 0 {
            label(ui, pos2(left + 6., y + 45.), "›", 19., MUTED);
            left += 20.;
        }
        if index == session.node {
            heading(ui, pos2(left, y + 45.), name, 14., MINT);
        } else {
            let w = ui
                .painter()
                .layout_no_wrap(name.into(), bold(14.), TEXT)
                .size()
                .x
                + 18.;
            if button(ui, rect(left, y + 31., w, 28.), name, None) {
                focus_after_key(ui, ("follow", node.path[depth].0));
                return Some(index);
            }
            left += w;
        }
    }

    let step = (r.width() + 8.) / native.choices.len() as f32;
    for choice in &native.choices {
        let i = choice.column;
        let area = rect(x + i as f32 * step, y + 69., step - 8., 44.);
        let a = &node.actions[i];
        let (mut name, color) = action(a, i);
        if !matches!(a.kind, Kind::Check | Kind::Fold) && name.len() <= 10 {
            name.push_str(" bb");
        }
        let outcome = match choice.next {
            Next::Decision(child) if session.study.decisions[child].hands.is_empty() => {
                "No live hands".into()
            }
            Next::Decision(child) => {
                if follow(ui, area, &name, color, child) {
                    let parent = node.path.last().map_or(start, |(_, name)| name.as_str());
                    focus_after_key(ui, parent);
                    return Some(child);
                }
                continue;
            }
            Next::Fold => format!("{} wins", ["IP", "OOP"][native.player]),
            Next::Showdown => format!("Showdown  ·  {} bb", chips(node.pot + a.amount)),
            Next::Deal { pot, .. } => format!("Next street  ·  {} bb", chips(pot)),
        };
        ui.painter().rect_filled(area, 8, WELL);
        ui.painter().text(
            area.center() - vec2(0., 9.),
            Align2::CENTER_CENTER,
            &name,
            fit(ui, &name, 14., area.width() - 8.),
            color,
        );
        ui.painter().text(
            area.center() + vec2(0., 9.),
            Align2::CENTER_CENTER,
            outcome,
            FontId::proportional(12.),
            MUTED,
        );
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

fn follow(ui: &Ui, area: Rect, name: &str, color: Color32, child: usize) -> bool {
    let pressed = hit(ui, area, ("follow", child));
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
    ui.painter().text(
        area.center() - vec2(6., 0.),
        Align2::CENTER_CENTER,
        name,
        fit(ui, name, 15., area.width() - 34.),
        color,
    );
    label(ui, area.right_center() - vec2(20., 1.), "›", 22., color);
    pressed.clicked()
}
