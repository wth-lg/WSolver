use super::*;

// Seat numbers are the comparison keys. If the full list won't fit,
// preview just the selected seat and leave the edits unobscured.
pub(super) fn show(ui: &Ui, area: Rect, old: &Exact, new: &Exact) {
    let Ok(next) = &new.table else { return };
    let players = next.field.players();
    if area.height() < 76. {
        return;
    }
    let all = area.height() >= 46. + players.len() as f32 * 28.;
    let rows = if all { players.len() } else { 1 };
    let pitch = ((area.height() - 46.) / rows as f32).min(40.);
    let h = 46. + rows as f32 * pitch;
    let box_area = Rect::from_center_size(area.center(), vec2(area.width(), h));
    ui.painter().rect_filled(box_area, 9, WELL);
    let r = box_area.shrink2(vec2(12., 0.));
    let x = r.left();
    let w = r.width();
    let before = x + 0.39 * w;
    let after = x + 0.64 * w;
    let bar = after + 18.;
    let top = r.top() + 20.;
    heading(ui, pos2(x, top), "Avg. prize", 15., TEXT);
    for (end, text) in [
        (before, "Current"),
        (after, "With list"),
        (r.right(), "New pool share"),
    ] {
        right(ui, pos2(end, top), text, 14., MUTED);
    }
    for i in 0..rows {
        let seat = if all { i } else { new.seats[0] };
        let player = &players[seat];
        let was = match &old.table {
            Err(_) => "—".into(),
            Ok(prev) => prev
                .field
                .players()
                .get(seat)
                .map_or_else(|| "New seat".to_string(), |p| prize(p.expected_prize)),
        };
        let expected = prize(player.expected_prize);
        let y = r.top() + 36. + pitch * (i as f32 + 0.5);
        let color = if seat == new.seats[0] { MINT } else { TEXT };
        let place = format!("Seat {}", seat + 1);
        label(ui, pos2(x, y), &place, 14., color);
        right(ui, pos2(before, y), &was, 15., MUTED);
        right(ui, pos2(after, y), &expected, 15., color);
        let share = if let Some(p) = player.prize_share {
            meter(
                ui,
                rect(bar, y - 3., r.right() - bar - 76., 6.),
                p,
                if seat == new.seats[0] { MINT } else { BLUE },
            );
            percent(p)
        } else {
            "No pool".into()
        };
        right(ui, pos2(r.right(), y), &share, 14., TEXT);
        readout(
            ui,
            rect(x, y - pitch / 2., w, pitch),
            ("prize preview", seat),
            || {
                format!(
                    "{place}. Expected prize now {was}. With this list {expected}. Pool share {share}."
                )
            },
        );
    }
}
