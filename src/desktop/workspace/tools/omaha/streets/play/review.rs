use super::*;

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    v: &View<'_>,
    reviews: &[Review],
    page: &mut usize,
    stats: &Measurement,
    ready: bool,
) {
    let (title, result) = match &v.next {
        Next::Act(_) => return,
        Next::Fold { folder, settlement } => (
            if *folder == v.seat {
                "You folded"
            } else {
                "Opponent folded"
            },
            settlement,
        ),
        Next::Showdown {
            order, settlement, ..
        } => {
            let title = if order.is_eq() {
                "Split pot"
            } else if order.is_gt() == (v.seat == 0) {
                "You won"
            } else {
                "Opponent won"
            };
            (title, settlement)
        }
    };
    let at = |y| r.min + vec2(0., y);
    heading(ui, at(17.), title, 22., TEXT);
    let mut net = format!("This deal  ·  {:+} chips net", result.net[v.seat]);
    for (i, n) in result.refund.iter().enumerate() {
        if *n > 0 {
            net.push_str(&format!("  ·  {n} returned to {}", SEAT[i]));
        }
    }
    heading(ui, at(54.), &net, 16., GOLD);
    let before = *page;
    if *page > 0
        && (button(
            ui,
            rect(r.right() - 166., at(80.).y, 90., 32.),
            "Previous",
            None,
        ) || shortcut(ui, Key::ArrowLeft))
        && ready
    {
        *page -= 1;
    } else if *page + 1 < reviews.len()
        && (button(ui, rect(r.right() - 68., at(80.).y, 68., 32.), "Next", None)
            || shortcut(ui, Key::ArrowRight))
        && ready
    {
        *page += 1;
    }
    if before != *page {
        let target = if *page + 1 == reviews.len() {
            "Previous"
        } else {
            "Next"
        };
        ui.memory_mut(|m| {
            m.move_focus(FocusDirection::None);
            m.request_focus(ui.make_persistent_id(target));
        });
        ui.ctx().request_discard("Review another decision");
    }
    let review = &reviews[*page];
    let event = v.events[review.event];
    let Step::Play(_, played) = event.step else {
        return;
    };
    let later = v.events[review.event..]
        .iter()
        .filter(|e| matches!(e.step, Step::Deal(_)))
        .count();
    let position = format!(
        "{}  ·  Decision {} of {}  ·  Paid {}",
        street(v.board.len() - later),
        *page + 1,
        reviews.len(),
        event.cost
    );
    heading(ui, at(96.), &position, 15., MINT);
    readout(ui, r.with_max_y(at(116.).y), "outcome", || {
        format!("{title}. {net}. {position}")
    });
    if let Some(values) = &review.reference {
        let moves: Vec<_> = values.iter().map(|row| action_name(row.action)).collect();
        let mix: Vec<_> = values.iter().map(|row| row.probability).collect();
        let ev: Vec<_> = values.iter().map(|row| row.net_ev).collect();
        let picked = values.iter().position(|v| v.action == played).unwrap();
        practice::Practice::comparison(ui, r, &moves, &mix, Some(&ev), picked, false);
    } else {
        let message = format!(
            "You chose {}. The original strategy has no support here. No EV or loss is available.",
            action_name(played)
        );
        paragraph(ui, r.with_min_y(at(160.).y), &message, TEXT);
        readout(ui, r.with_min_y(at(160.).y), "unsupported", || {
            message.clone()
        });
    }
    let status = format!(
        "Original strategy  ·  {}  ·  {} rounds",
        stats.status, stats.rounds
    );
    let loss = "EV loss compares each move to the best average for your cards.";
    let note = "Untrained hands may mix moves equally.";
    let hint = if reviews.len() > 1 {
        "Left / right to review  ·  N to redeal from this line"
    } else {
        "N  ·  New deal from the same starting line"
    };
    let at = |dy| r.left_bottom() - vec2(0., dy);
    heading(ui, at(113.), &status, 14., stats.color);
    label(ui, at(90.), &stats.score, 14., MUTED);
    label(ui, at(68.), loss, 14., TEXT);
    label(ui, at(45.), note, 14., MUTED);
    label(ui, at(17.), hint, 14., MUTED);
    readout(ui, r.with_min_y(at(125.).y), "summary", || {
        format!("{status}. {}. {loss} {note} {hint}", stats.score)
    });
}
