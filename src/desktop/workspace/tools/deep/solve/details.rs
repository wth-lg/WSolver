use super::{
    Answer, Spot, amount, grid, key,
    result::{percent, price},
    seat, title,
};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(super) fn show(
    ui: &Ui,
    head: Rect,
    area: Rect,
    spot: &Spot,
    a: &Answer,
    reference: usize,
) -> Option<usize> {
    if button(
        ui,
        head.with_min_x(head.right() - 163.),
        "Back to prices",
        None,
    ) || key(ui, Key::Escape)
    {
        ui.ctx().request_discard("Show preflop reply");
        return None;
    }
    heading(ui, head.left_center(), "Compare prices", 20., TEXT);
    let (cards, v) = grid::data(a, a.selection);
    let d = &a.decision;
    let pos = spot.pos();
    let actor = d.actor;
    let posted = pos.bets()[actor] + spot.game.ante;
    let name = |i: usize| {
        let m = d.actions[i];
        let cost = pos.play(actor, m).unwrap().bets()[actor] - pos.bets()[actor];
        title(m, cost)
    };
    panel(ui, area);
    let r = area.shrink(20.);
    let at = |f: f32, y: f32| r.min + vec2(f * r.width(), y);
    for (i, c) in cards.into_iter().enumerate() {
        card(ui, rect(r.left() + 45. * i as f32, r.top(), 40., 54.), c);
    }
    let who = format!(
        "{}   ·   Pot {} bb",
        seat(spot.game.stacks.len(), actor),
        amount(spot.pot(pos))
    );
    heading(ui, r.min + vec2(105., 13.), &who, 18., TEXT);
    let hint = "Choose a move below to compare every other move against it.";
    label(ui, r.min + vec2(105., 41.), hint, 14., MUTED);
    let count = |n: usize| {
        if n < 1000 {
            n.to_string()
        } else {
            format!("{},{:03}", n / 1000, n % 1000)
        }
    };
    let count = format!(
        "{} deals   ·   {} effective",
        count(v.samples),
        count(v.effective.round() as usize)
    );
    right(ui, at(1., 15.), &count, 15., MUTED);
    readout(ui, r.with_max_y(r.top() + 56.), "price baseline", || {
        format!("{who}. {}. {count}. {hint}", card_names(&cards))
    });
    let basis = format!("vs {}", name(reference));
    let grid = [
        (0.409, "From here"),
        (0.635, &basis),
        (0.795, "Error on gap"),
        (1., "Untrained replies"),
    ];
    label(ui, at(0., 84.), "Compare against", 15., MUTED);
    for (x, t) in grid {
        right(ui, at(x, 84.), t, 15., MUTED);
    }
    let step = ((r.height() - 196.) / d.actions.len() as f32).min(56.);
    for (i, _) in d.actions.iter().enumerate() {
        let y = 104. + step * (i as f32 + 0.5);
        let name = name(i);
        let h = (step - 6.).min(40.);
        let selected = i == reference;
        if button(
            ui,
            rect(r.left(), at(0., y).y - h / 2., r.width() * 0.249, h),
            &name,
            selected.then_some(MINT),
        ) && !selected
        {
            ui.ctx()
                .request_discard("Change the baseline for price gaps");
            return Some(i);
        }
        let v0 = price((v.action(i).unwrap().mean + f64::from(posted)) / 2.);
        let diff = v.difference(i, reference).unwrap();
        let gap = price(diff.mean / 2.);
        let err = format!("{:.4}", diff.error / 2.);
        let missed = v.fallback(i).unwrap();
        let missing = percent(missed);
        for ((x, _), t) in grid.into_iter().zip([&v0, &gap, &err, &missing]) {
            let ink = if x == 1. && missed > 0. {
                GOLD
            } else if x == 0.635 && selected {
                MINT
            } else {
                TEXT
            };
            right(ui, at(x, y), t, 16., ink);
        }
        let row = Rect::from_min_max(at(0.26, y - 15.), at(1., y + 15.));
        readout(ui, row, ("price gap", i), || {
            format!(
                "{name}. From here {v0} bb. {gap} bb {basis}. Error on gap {err} bb. Untrained replies on {missing} of deals."
            )
        });
    }
    let foot = r.with_min_y(r.bottom() - 83.);
    let text = "Prices include the cost of each move. The gap and its standard error use the same deals for both moves. The last column counts weighted deals where at least one later hand had no observations and used equal chances. This can move the price even when the error looks small.";
    paragraph(ui, foot, text, MUTED);
    readout(ui, foot, "price caveats", || text.into());
    Some(reference)
}
