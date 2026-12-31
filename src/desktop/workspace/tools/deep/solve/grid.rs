use super::{
    Answer, Card, Spot, Values, key,
    result::{percent, price},
    title,
};
use crate::desktop::{
    model::class,
    paint::*,
    workspace::tools::table::hands::{Grid, action_color},
};
use chop_solver::equity::combo_cards;
use eframe::egui::*;

pub(super) fn data(a: &Answer, h: usize) -> ([Card; 2], &Values) {
    if h == a.row {
        return (a.cards, &a.hand);
    }
    let row = &a.check.chart.hands[h];
    (
        combo_cards(row.representative as usize),
        a.refined[h].as_ref().unwrap_or(&row.values),
    )
}

pub(super) fn show(
    ui: &Ui,
    head: Rect,
    b: Rect,
    spot: &Spot,
    a: &Answer,
    h: &mut usize,
    focus: bool,
) -> Option<bool> {
    heading(ui, head.left_center(), "Choose a starting hand", 20., TEXT);
    if button(
        ui,
        head.with_min_x(head.right() - 160.),
        "Keep current hand",
        None,
    ) || key(ui, Key::Escape)
        || key(ui, Key::G)
    {
        return Some(false);
    }
    let go = button(
        ui,
        rect(head.right() - 330., head.top(), 160., head.height()),
        "Use this hand",
        Some(MINT),
    );
    let edge = b.left() + b.width() * 0.556;
    let left = b.with_max_x(edge - 7.);
    let right_pane = b.with_min_x(edge + 7.);
    panel(ui, left);
    panel(ui, right_pane);
    let inside = left.shrink(15.);
    let grid = inside.with_max_y(inside.bottom() - 32.);
    let d = &a.decision;
    Grid {
        actions: &d.actions,
        focus,
        pool: None,
    }
    .draw(ui, grid, h, |i| d.classes[i].strategy());
    let help = "Pairs on the diagonal   ·   s = suited   ·   o = different suits";
    label(ui, inside.left_bottom() - vec2(0., 6.), help, 14., MUTED);
    readout(
        ui,
        inside.with_min_y(inside.bottom() - 29.),
        "grid help",
        || help.into(),
    );
    let r = right_pane.shrink(19.);
    let at = |f: f32, y: f32| r.min + vec2(r.width() * f, y);
    let hand = class(*h);
    let row = &d.classes[*h];
    let group = &a.check.chart.hands[*h];
    let (cards, v) = data(a, *h);
    for (i, c) in cards.into_iter().enumerate() {
        card(ui, rect(r.left() + i as f32 * 49., r.top(), 43., 60.), c);
    }
    let what = format!("{hand}   ·   {} combinations", group.combinations);
    heading(ui, at(0., 14.) + vec2(105., 0.), &what, 17., TEXT);
    let prob = format!("{:.4}% of this range", group.probability * 100.);
    label(ui, at(0., 45.) + vec2(105., 0.), &prob, 15., MINT);
    let info = if row.strategy().is_some() {
        format!("{} visits in {} batches", row.visits, row.updates)
    } else {
        "Unobserved   ·   No strategy".to_owned()
    };
    label(ui, at(0., 89.), &info, 14., MUTED);
    readout(
        ui,
        Rect::from_min_max(r.min, at(1., 108.)),
        "grid selection",
        || format!("{what}. Example {}. {prob}. {info}.", card_names(&cards)),
    );
    label(ui, at(0., 129.), "Move", 14., MUTED);
    right(ui, at(0.68, 129.), "How often", 14., MUTED);
    right(ui, at(1., 129.), "From here", 14., MUTED);
    let pos = spot.pos();
    let paid = pos.bets()[d.actor] + spot.game.ante;
    let step = ((r.height() - 250.) / d.actions.len() as f32).min(56.);
    for (i, &m) in d.actions.iter().enumerate() {
        let cost = pos.play(d.actor, m).unwrap().bets()[d.actor] - pos.bets()[d.actor];
        let name = title(m, cost);
        let value = price((v.action(i).unwrap().mean + f64::from(paid)) / 2.);
        let rate = row
            .strategy()
            .map_or_else(|| "Unknown".into(), |p| percent(p[i]));
        let y = 149. + step * (i as f32 + 0.5);
        label(ui, at(0., y), &name, 15., action_color(&d.actions, m));
        right(ui, at(0.68, y), &rate, 15., TEXT);
        right(ui, at(1., y), &value, 15., TEXT);
        readout(
            ui,
            Rect::from_min_max(at(0., y - 13.), at(1., y + 13.)),
            ("class action", i),
            || format!("{name}. {rate}. From here {value} bb."),
        );
    }
    let foot = r.with_min_y(r.bottom() - 78.);
    let note = format!(
        "One example pair per class. Prices use {} deals and include the cost of each move. Use the arrows, then press Return to see the errors.",
        v.samples
    );
    paragraph(ui, foot, &note, MUTED);
    readout(ui, foot, "preview count", || note.clone());
    (go || key(ui, Key::Enter)).then_some(true)
}
