use super::*;
use crate::desktop::paint::right;
pub(super) fn details(ui: &mut Ui, a: Rect, s: &Solution, roles: [&str; 2]) -> bool {
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    let g = s.game();
    let e = s.evaluation();
    let c = g.chips();
    let b = g.budget();
    let bb = f64::from(c.blind);
    let pct = e.gap() * 100. / f64::from(c.pot);
    let title = "How accurate is this solve?";
    heading(ui, row(0., 30.).left_center(), title, 21., TEXT);
    let score = format!("Local gap   {pct:.5}%   ·   {:.5} bb", e.gap() / bb);
    heading(
        ui,
        row(45., 27.).left_center(),
        &score,
        18.,
        if pct > 1. { GOLD } else { MINT },
    );
    let help = "If one player keeps this strategy, how much more could the other win by adapting perfectly? The local gap is the average of those two gains.";
    paragraph(ui, row(86., 86.), help, MUTED);
    let mut summary = format!("{title} {score}. {help} ");
    let at = |y: f32, f: f32| pos2(a.left() + f * a.width(), a.top() + y);
    label(ui, at(176., 0.), "Player", 14., MUTED);
    for (x, t) in [(0.54, "Now"), (0.78, "Best reply"), (1., "Gain")] {
        right(ui, at(176., x), t, 14., MUTED);
    }
    for (i, (&name, v)) in roles.iter().zip(&e.seats).enumerate() {
        let y = 211. + 35. * i as f32;
        let now = format!("{:.4}", v.played / bb);
        let best = format!("{:.4}", v.best / bb);
        let benefit = format!("{:.4}", (v.best - v.played).max(0.) / bb);
        label(ui, at(y, 0.), name, 15., TEXT);
        right(ui, at(y, 0.54), &now, 15., TEXT);
        right(ui, at(y, 0.78), &best, 15., TEXT);
        right(ui, at(y, 1.), &benefit, 15., MINT);
        summary.push_str(&format!(
            "{name}. Now {now} bb. Best reply {best} bb. Gain {benefit} bb. "
        ));
    }
    let count = format!(
        "{} turns   ·   All legal rivers   ·   {} rounds",
        b.turns,
        s.rounds()
    );
    heading(ui, row(276., 23.).left_center(), &count, 15., TEXT);
    let note = if b.complete {
        "These values start at the flop, in bb. Replies can only use the allowed bet sizes and the cards visible at each decision. The earlier preflop play stays fixed."
    } else {
        "These values start at the flop, in bb. Both players know the turn must be in the selected set. Earlier play stays fixed. Other turns or bets can change the result."
    };
    paragraph(ui, row(311., 91.), note, MUTED);
    readout(ui, a, "flop accuracy", || {
        format!("{summary}{count}. {note}")
    });
    button(
        ui,
        a.with_min_y(a.bottom() - 44.).with_min_x(a.center().x + 4.),
        "Back to solution",
        None,
    ) || key(ui, Key::Escape)
}
