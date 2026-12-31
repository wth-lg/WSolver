use super::super::{result::percent, seat, title};
use super::{Answer, Spot, View, key};
use crate::desktop::{
    model::class,
    paint::*,
    workspace::tools::table::hands::{Grid, action_color},
};
use eframe::egui::*;

pub(super) fn show(
    ui: &Ui,
    head: Rect,
    b: Rect,
    spot: &Spot,
    a: &Answer,
    state: (usize, usize, bool),
) -> View {
    let (step, mut hand, focus) = state;
    if button(
        ui,
        head.with_min_x(head.right() - 151.),
        "Back to move",
        None,
    ) || key(ui, Key::Escape)
        || key(ui, Key::G)
    {
        ui.ctx().request_discard("Review earlier action");
        return View::Move(step);
    }
    let d = &a.earlier[step];
    let player = seat(spot.game.stacks.len(), d.actor);
    let title_text = format!("{player}   ·   Range at move {}", step + 1);
    heading(ui, head.left_center(), &title_text, 20., TEXT);
    let x = b.left() + b.width() * 0.556;
    let board = b.with_max_x(x - 7.);
    let detail = b.with_min_x(x + 7.);
    panel(ui, board);
    panel(ui, detail);
    let inner = board.shrink(15.);
    Grid {
        actions: &d.actions,
        focus,
        pool: None,
    }
    .draw(ui, inner.with_max_y(inner.bottom() - 32.), &mut hand, |i| {
        d.classes[i].strategy()
    });
    let help = "Use the arrows to browse. Dark hands have no measured mix.";
    label(ui, inner.left_bottom() - vec2(0., 6.), help, 14., MUTED);
    readout(
        ui,
        inner.with_min_y(inner.bottom() - 29.),
        "prior chart",
        || format!("{title_text}. {help}"),
    );

    let mut before = spot.clone();
    before.line.truncate(step);
    let pos = before.pos();
    let choice = |i: usize| {
        let m = d.actions[i];
        title(
            m,
            pos.play(d.actor, m).unwrap().bets()[d.actor] - pos.bets()[d.actor],
        )
    };
    let mut weight = 1.;
    let mut missing = false;
    for (i, previous) in a.earlier[..step].iter().enumerate() {
        if previous.actor != d.actor {
            continue;
        }
        let j = previous
            .actions
            .iter()
            .position(|&m| m == spot.line[i])
            .unwrap();
        weight *= if let Some(row) = previous.classes[hand].strategy() {
            row[j]
        } else {
            missing = true;
            1. / previous.actions.len() as f64
        };
    }
    let actor_move = d
        .actions
        .iter()
        .position(|&m| m == spot.line[step])
        .unwrap();
    let row = &d.classes[hand];
    let strategy = row.strategy();
    let after = weight * strategy.map_or(1. / d.actions.len() as f64, |v| v[actor_move]);
    let r = detail.shrink(19.);
    let at = |y| r.min + vec2(0., y);
    let what = format!("{}   ·   {}", class(hand), choice(actor_move));
    heading(ui, at(12.), &what, 19., TEXT);
    let status = if strategy.is_some() {
        format!("{} visits across {} batches", row.visits, row.updates)
    } else {
        "No measured mix. Using equal choices.".to_string()
    };
    label(
        ui,
        at(43.),
        &status,
        15.,
        if strategy.is_some() { MUTED } else { GOLD },
    );
    readout(ui, r.with_max_y(r.top() + 61.), "earlier class", || {
        format!("{what}. {status}")
    });
    let h = ((r.height() - 231.) / d.actions.len() as f32).min(52.);
    for (i, &m) in d.actions.iter().enumerate() {
        let y = 76. + h * (i as f32 + 0.5);
        let name = choice(i);
        let rate = strategy.map_or_else(|| "Unknown".into(), |v| percent(v[i]));
        let bounds = r
            .with_min_y(r.top() + y - h / 2. + 1.)
            .with_max_y(r.top() + y + h / 2. - 1.);
        if i == actor_move {
            ui.painter().rect_filled(bounds, 6, WELL);
        }
        label(
            ui,
            bounds.left_center() + vec2(10., 0.),
            &name,
            15.,
            action_color(&d.actions, m),
        );
        right(ui, bounds.right_center() - vec2(10., 0.), &rate, 15., TEXT);
        readout(ui, bounds, ("prior move", i), || {
            format!(
                "{name}. {rate}. {}",
                if i == actor_move { "Played here." } else { "" }
            )
        });
    }
    let y = r.height() - 132.;
    let path = format!("Before {}   →   After {}", percent(weight), percent(after));
    heading(ui, at(y), &path, 17., MINT);
    let info = if missing || strategy.is_none() {
        "The likelihood of this player’s actions with this hand uses equal choices for at least one missing mix. It excludes all other players."
    } else {
        "This is how often a player with this hand would take their own actions so far. It excludes other players’ cards and actions."
    };
    paragraph(ui, r.with_min_y(r.top() + y + 24.), info, MUTED);
    readout(
        ui,
        r.with_min_y(r.top() + y - 15.),
        "earlier likelihood",
        || format!("{path}. {info}"),
    );
    View::Range {
        step,
        hand,
        focus: false,
    }
}
