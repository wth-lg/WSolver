use super::*;

pub(super) fn show(ui: &Ui, row: Rect, area: Rect, s: &Study, r: &Session, focus: bool) -> Turn {
    let d = &r.drill;
    let misses = d.count() - d.score();
    let title = format!(
        "{}   ·   {} of {} matched",
        if r.retry {
            "Retry complete"
        } else if d.decision().is_some() {
            "Spot complete"
        } else {
            "Round complete"
        },
        d.score(),
        d.count()
    );
    heading(ui, row.left_center(), &title, 20., TEXT);
    panel(ui, area);
    let b = area.shrink(22.);
    let y = b.top() + 12.;
    let xs = [0.04, 0.19, 0.38, 0.60, 0.82].map(|v| b.left() + b.width() * v);
    for (x, h) in xs
        .into_iter()
        .zip(["Hand", "Seat", "Your move", "Model", "Chart"])
    {
        heading(ui, pos2(x, y), h, 15., MUTED);
    }
    let step = ((b.height() - 136.) / 6.).clamp(49., 72.);
    let mut spoken = format!("{title}.");
    for (i, a) in d.answers().iter().enumerate() {
        let y = y + step * (i + 1) as f32;
        let e = a.exercise;
        let spot = s.decision(e.node);
        let bar = rect(b.left(), y - step * 0.5 + 3., b.width(), step - 6.);
        ui.painter().rect_filled(bar, 7, WELL);
        let lead = &spot.moves[e.column].text;
        let pick = &spot.moves[a.picked].text;
        let name = class(e.class);
        let col = if a.matched() { MINT } else { GOLD };
        let dot = pos2(bar.left() + 15., y);
        ui.painter().circle_filled(dot, 5., col);
        combo(
            ui,
            rect(xs[0] - 2., y - 16., 60., 32.),
            chart::hand(e.class),
        );
        heading(ui, pos2(xs[0] + 69., y), &name, 15., TEXT);
        label(ui, pos2(xs[1], y), spot.actor(), 16., TEXT);
        label(ui, pos2(xs[2], y), pick, 16., col);
        heading(ui, pos2(xs[3], y), lead, 16., TEXT);
        spoken += &format!(
            " Hand {} {name}, {}. You chose {pick}. Model {lead}.",
            i + 1,
            spot.actor()
        );
        let open = rect(xs[4], y - 17., bar.right() - xs[4] - 10., 34.);
        if button(ui, open, &format!("Review hand {}", i + 1), None) {
            return Turn::Review(Prompt {
                node: e.node,
                actor: e.actor,
                class: e.class,
            });
        }
    }
    let space = b
        .with_min_y(y + step * (d.count() as f32 + 0.5) + 10.)
        .with_max_y(b.bottom() - 69.);
    if space.height() >= 125. {
        let answers = d.answers();
        let a = answers.iter().find(|a| !a.matched()).unwrap_or(&answers[0]);
        let e = a.exercise;
        let spot = s.decision(e.node);
        let cards = chart::hand(e.class);
        let title = format!(
            "{}   ·   {}   ·   {}",
            class(e.class),
            spot.actor(),
            spot.line
        );
        let explain = play::comparison(s, *a);
        let b = Rect::from_center_size(
            space.center(),
            vec2(space.width(), space.height().min(152.)),
        );
        ui.painter().rect_filled(b, 10, rgb(26, 52, 57));
        for (i, c) in cards.iter().enumerate() {
            card(
                ui,
                rect(
                    b.left() + 22. + 68. * i as f32,
                    b.center().y - 42.,
                    60.,
                    84.,
                ),
                *c,
            );
        }
        let text = b.shrink(18.).with_min_x(b.left() + 181.);
        heading(ui, text.left_center() - vec2(0., 27.), &title, 18., MINT);
        paragraph(ui, text.with_min_y(text.center().y - 3.), &explain, TEXT);
        spoken += &format!(" {title}. {explain}");
    }
    let note = if let Some(m) = r.message {
        m.to_string()
    } else if let Some(a) = d.only_answer() {
        let name = match a {
            Action::Call => "calls",
            Action::Fold => "folds",
            Action::Check => "checks",
            Action::RaiseTo(_) => "raises",
        };
        format!(
            "Only {name} passed here ({} hands). Check the chart for how often to play each move.",
            d.pool_size()
        )
    } else if d.decision().is_some() {
        format!(
            "{} hands passed here. These are selected examples. Your score counts matching moves.",
            d.pool_size()
        )
    } else {
        format!(
            "{} hands passed both runs. These exercises are chosen for variety. Your score counts matching moves.",
            d.pool_size()
        )
    };
    let bottom = b.with_min_y(b.bottom() - 46.);
    paragraph(ui, bottom.with_max_x(b.right() - 370.), &note, MUTED);
    readout(ui, b, "round summary", || format!("{spoken} {note}"));
    if misses > 0
        && action(
            ui,
            rect(b.right() - 348., bottom.top(), 168., 46.),
            "Retry misses",
            focus,
            Some(GOLD),
        )
    {
        return Turn::Retry;
    }
    if action(
        ui,
        bottom.with_min_x(b.right() - 168.),
        "New 6 hands",
        focus && misses == 0,
        Some(MINT),
    ) {
        return Turn::New;
    }
    Turn::Stay
}
