use super::*;

#[derive(Clone, Copy)]
pub(super) enum Preview {
    One,
    Five,
}

pub(super) fn preview(
    ui: &mut Ui,
    r: Rect,
    study: &Study,
    mode: Preview,
    key: Option<Key>,
) -> Option<Command> {
    let board = &study.board;
    let center = r.center();
    let (title, keep) = match board.len() {
        3 => ("Draw all three flop cards", 0),
        4 => ("Keep the flop and draw the turn", 3),
        _ => ("Keep the first four cards and draw the river", 4),
    };
    let title = match mode {
        Preview::One => title.to_owned(),
        Preview::Five => format!("Five boards   ·   {title}"),
    };
    centered(ui, center - vec2(0., 171.), &title, 23., TEXT);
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
    let sampling = "The board is drawn from both starting ranges before betting. It can repeat.";
    let (lines, solve_label, command) = match mode {
        Preview::One => (
            [
                sampling,
                "Solving ends this hand. We deal only if the line is reached and the accuracy target is met.",
                "“New hand” deals again on the drawn board. “Use Study board” restores the original.",
            ],
            "Solve new board",
            Command::Redraw,
        ),
        Preview::Five => {
            let spot = study.solved.tree().spot();
            let method = match study.solved.method() {
                wsolver::navigation::Method::Native => "Native",
                wsolver::navigation::Method::Compact(_) => "Compact",
            };
            let time = spot
                .max_seconds
                .map_or_else(String::new, |s| format!(" or {s} s"));
            let cost = format!(
                "One {method} solve per board   ·   Limit {} iterations{time}   ·   You start each solve",
                spot.max_iterations
            );
            centered(ui, center + vec2(0., 123.), &cost, 16., MINT);
            (
                [
                    sampling,
                    "We deal your hand from those reaching this decision. Choose one action per board.",
                    "Starting ends this hand. Unavailable lines and missed targets count as ungraded.",
                ],
                "Start drill",
                Command::Start,
            )
        }
    };
    for (i, text) in lines.iter().enumerate() {
        ui.painter().text(
            center + vec2(0., 36. + i as f32 * 25.),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(16.),
            MUTED,
        );
    }
    let y = match mode {
        Preview::One => 150.,
        Preview::Five => 185.,
    };
    let cancel = Rect::from_center_size(center + vec2(-107., y), vec2(136., 46.));
    let solve = Rect::from_center_size(center + vec2(77., y), vec2(200., 46.));
    if key == Some(Key::Escape) || (button(ui, cancel, "Cancel", None) && !repeating(ui)) {
        return Some(Command::Cancel);
    }
    (button(ui, solve, solve_label, Some(MINT)) && !repeating(ui)).then_some(command)
}
