use super::*;

pub(super) fn preview(ui: &mut Ui, r: Rect, board: &[Card], key: Option<Key>) -> Option<Command> {
    let center = r.center();
    let (title, keep) = match board.len() {
        3 => ("Draw all three flop cards", 0),
        4 => ("Keep the flop and draw the turn", 3),
        _ => ("Keep the first four cards and draw the river", 4),
    };
    centered(ui, center - vec2(0., 171.), title, 23., TEXT);
    for (i, &c) in board.iter().enumerate() {
        let x = (i as f32 - (board.len() - 1) as f32 / 2.) * 77.;
        let slot = Rect::from_center_size(center + vec2(x, -85.), vec2(63., 88.));
        if i < keep {
            card(ui, slot, c);
        } else {
            ui.painter().rect_filled(slot, 8, WELL);
            outline(ui, slot, 8, MINT);
            centered(ui, slot.center(), "?", 30., MINT);
        }
    }
    centered(
        ui,
        center,
        "Keep the same Study line, bet sizes, pot and stacks.",
        17.,
        TEXT,
    );
    for (i, text) in [
        "The board is drawn from both starting ranges before betting. It can repeat.",
        "Solving ends this hand. We deal only if the line is reached and the accuracy target is met.",
        "“New hand” deals again on the drawn board. “Use Study board” restores the original.",
    ]
    .iter()
    .enumerate()
    {
        ui.painter().text(
            center + vec2(0., 36. + i as f32 * 25.),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(16.),
            MUTED,
        );
    }
    let cancel = Rect::from_center_size(center + vec2(-107., 150.), vec2(136., 46.));
    let solve = Rect::from_center_size(center + vec2(77., 150.), vec2(200., 46.));
    if key == Some(Key::Escape) || (button(ui, cancel, "Cancel", None) && !repeating(ui)) {
        return Some(Command::Cancel);
    }
    (button(ui, solve, "Solve new board", Some(MINT)) && !repeating(ui)).then_some(Command::Redraw)
}
