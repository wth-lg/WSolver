use super::{FULL, ResultView, bb, key, result::rate};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(super) fn compare(ui: &Ui, row: Rect) -> bool {
    button(
        ui,
        rect(row.right() - 363., row.top(), 182., row.height()),
        "Compare hands",
        Some(MINT),
    ) || key(ui, Key::C)
}

pub(super) fn show(ui: &mut Ui, row: Rect, area: Rect, v: &ResultView) -> bool {
    if button(
        ui,
        row.with_min_x(row.right() - 171.),
        "Back to results",
        None,
    ) || key(ui, Key::Escape)
        || key(ui, Key::I)
    {
        return true;
    }
    heading(ui, row.left_center(), "Read the two games", 19., TEXT);
    let spot = v.spot;
    let sol = &v.both.solved;
    let [first, last] = sol.plan().runouts().chance().seats().map(|s| FULL[s]);
    let half = area.left() + area.width() * 0.413;
    let a = area.with_max_x(half - 7.);
    let b = area.with_min_x(half + 7.);
    panel(ui, a);
    panel(ui, b);
    let a = a.shrink(21.);
    let b = b.shrink(21.);
    let pt = |y| a.min + vec2(0., y);
    let [old, new] = [&v.only, &v.both].map(|g| {
        let exact = g.start.hand(spot.id()).unwrap().offers[1].frequency;
        [exact, g.start.mix().unwrap()[1].1]
    });
    for (j, &c) in spot.pair.iter().enumerate() {
        card(ui, rect(a.left() + 51. * j as f32, a.top(), 45., 63.), c)
    }
    for (j, &c) in spot.board.iter().enumerate() {
        card(
            ui,
            rect(a.right() - 184. + 47. * j as f32, a.top() + 5., 40., 54.),
            c,
        )
    }
    let title = format!("{first}   ·   {} bb bet", bb(spot.bet));
    heading(ui, pt(103.), &title, 18., TEXT);
    readout(ui, a.with_max_y(pt(120.).y), "guide pair", || {
        format!(
            "Read the two games. {title}. Hand {}. Board {}.",
            card_names(&spot.pair),
            card_names(&spot.board)
        )
    });
    let x = a.left() + a.width() * 0.678;
    right(ui, pos2(x, pt(154.).y), "This hand", 14., MUTED);
    right(ui, pos2(a.right(), pt(154.).y), "Range", 14., MUTED);
    for (i, (label_text, vals)) in [("No river bets", old), ("Can bet river", new)]
        .into_iter()
        .enumerate()
    {
        let y = pt(193. + 42. * i as f32).y;
        let hue = if i == 1 { MINT } else { TEXT };
        let [hand, range] = vals.map(rate);
        label(ui, pos2(a.left(), y), label_text, 16., hue);
        right(ui, pos2(x, y), &hand, 16., hue);
        right(ui, pos2(a.right(), y), &range, 16., hue);
        readout(
            ui,
            rect(a.left(), y - 18., a.width(), 36.),
            ("guide bets", i),
            || format!("{label_text}. This hand {hand}. Range {range}."),
        );
    }
    let shift = (new[0] - old[0]) * 100.;
    let title = if shift.abs() < 0.005 {
        "Almost no change".to_owned()
    } else {
        let trend = if shift > 0. { "Up" } else { "Down" };
        format!("{trend} {:.2} percentage points", shift.abs())
    };
    let delta = a.with_min_y(pt(273.).y);
    ui.painter().rect_filled(delta, 10, WELL);
    let inside = delta.shrink(16.);
    heading(ui, inside.min + vec2(0., 12.), &title, 17., MINT);
    let why = "The range counts every hand you could have here. More likely hands count more. Both players adjust when the river options change.";
    paragraph(ui, inside.with_min_y(inside.top() + 40.), why, TEXT);
    readout(ui, delta, "guide shift", || {
        format!("This hand. {title}. {why}")
    });
    let moves = &v.both.start.hand(spot.id()).unwrap().offers;
    let paid = sol.plan().chips().paid[0];
    let diff = (moves[1].played - moves[0].played) / 2.;
    let cost = if diff.abs() < 0.00005 {
        "Both moves are nearly tied".to_owned()
    } else {
        let better = if diff > 0. { "Betting" } else { "Checking" };
        format!("{better} leads by {:.4} bb", diff.abs())
    };
    let ev = sol.evaluation();
    let gap = ev.gap() / 2.;
    let [a0, a1] = ev
        .seats
        .each_ref()
        .map(|p| (p.best - p.played).max(0.) / 2.);
    let count = (new[0] * 100.).round() as u32;
    let frequency = if count == 1 {
        "About 1 bet per 100 chances".to_string()
    } else {
        format!("About {count} bets per 100 chances")
    };
    let checks = match count {
        100 => "almost never check".to_string(),
        99 => "check about once".to_string(),
        0 => "almost always check".to_string(),
        n => format!("check about {} times", 100 - n),
    };
    let mix = format!(
        "Imagine getting these cards here 100 times with river bets allowed. You’d {checks} and bet the rest. This frequency tells you how often to bet. Your chance of winning is a separate number."
    );
    let compare = format!(
        "Compare check and bet in the same row. Both estimates include the {} bb already paid. Small leads can change as the solver trains.",
        bb(paid)
    );
    let precision = format!("Turn game gap   ·   {gap:.6} bb");
    let note = format!(
        "Against a fixed opponent, {first} can gain {a0:.6} bb and {last} can gain {a1:.6} bb. The gap averages both gains across the game. An individual hand can have a larger error."
    );
    let pitch = (b.height() / 3.).min(212.);
    for (i, (head, text)) in [(frequency, mix), (cost, compare), (precision, note)]
        .into_iter()
        .enumerate()
    {
        let r = rect(b.left(), b.top() + i as f32 * pitch, b.width(), pitch);
        if i > 0 {
            ui.painter()
                .hline(r.x_range(), r.top() - 7., Stroke::new(1., LINE));
        }
        heading(ui, r.min + vec2(0., 21.), &head, 18., TEXT);
        paragraph(ui, r.with_min_y(r.top() + 49.), &text, MUTED);
        readout(ui, r, ("guide step", i), || format!("{head}. {text}"));
    }
    false
}
