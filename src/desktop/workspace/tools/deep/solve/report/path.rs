use super::super::super::felt;
use super::super::{seat, title};
use super::{Answer, Spot, View, key, metric, number, options};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(super) fn show(ui: &Ui, head: Rect, area: Rect, spot: &Spot, a: &Answer, i: usize) -> View {
    let n = spot.line.len();
    let title_text = format!("Earlier moves   ·   {} of {n}", i + 1);
    heading(ui, head.left_center(), &title_text, 20., TEXT);
    if button(
        ui,
        head.with_min_x(head.right() - 155.),
        "Back to report",
        None,
    ) || key(ui, Key::Escape)
    {
        ui.ctx().request_discard("Return to coverage");
        return View::Summary;
    }
    if button(
        ui,
        rect(head.right() - 608., head.top(), 154., 36.),
        "Inspect range",
        None,
    ) || key(ui, Key::G)
    {
        ui.ctx()
            .request_discard("Inspect the earlier player’s choices");
        return View::Range {
            step: i,
            hand: a.selection,
            focus: true,
        };
    }
    let mut selected = i;
    if i > 0
        && (button(
            ui,
            rect(head.right() - 444., head.top(), 135., 36.),
            "Previous move",
            None,
        ) || key(ui, Key::ArrowLeft))
    {
        selected -= 1;
    }
    if i + 1 < n
        && (button(
            ui,
            rect(head.right() - 300., head.top(), 135., 36.),
            "Next move",
            Some(MINT),
        ) || key(ui, Key::ArrowRight))
    {
        selected += 1;
    }
    if key(ui, Key::Home) {
        selected = 0;
    }
    if key(ui, Key::End) {
        selected = n - 1;
    }
    if i != selected {
        ui.ctx().request_discard("Review selected move");
        return View::Move(selected);
    }

    let x = area.left() + area.width() * 0.57;
    let mut before = spot.clone();
    before.line.truncate(i);
    let pos = before.pos();
    felt::show(ui, area.with_max_x(x - 6.), &before, pos);
    let step = a.profile.fixed().steps()[i];
    let after = pos.play(step.seat, step.action).unwrap();
    let action = title(step.action, after.bets()[step.seat] - pos.bets()[step.seat]);
    let right_side = area.with_min_x(x + 6.);
    panel(ui, right_side);
    let r = right_side.shrink(20.);
    let at = |y| r.min + vec2(0., y);
    let actor = seat(pos.bets().len(), step.seat);
    heading(ui, at(12.), actor, 18., TEXT);
    heading(ui, at(55.), &action, 23., MINT);
    let stage = a.stages.iter().rev().find(|s| s.at <= i).unwrap();
    let rule = options::name(stage.options.rule);
    let status = if stage.at == 0 {
        "Opening solve".to_owned()
    } else {
        format!("Solve at move {}", stage.at + 1)
    };
    let source = format!(
        "{status}   ·   {rule}   ·   {} batches",
        stage.options.batches
    );
    label(ui, at(93.), &source, 14., MUTED);
    readout(ui, r.with_max_y(r.top() + 108.), "earlier play", || {
        format!("{title_text}. {actor}. {action}. {source}")
    });
    metric(
        ui,
        r,
        141.,
        "Effective training deals",
        &number(stage.effective.round() as u64),
        TEXT,
    );
    metric(
        ui,
        r,
        176.,
        "Unobserved hands",
        &format!("{} of 169", step.unseen),
        TEXT,
    );
    metric(
        ui,
        r,
        211.,
        "Equal choices used",
        &format!("{:.3}%", step.fallback * 100.),
        TEXT,
    );
    metric(
        ui,
        r,
        246.,
        "Under eight updates",
        &format!("{:.3}%", step.thin * 100.),
        if step.thin > 0.25 { GOLD } else { TEXT },
    );
    let why = if let Some(prev) = stage.before
        && stage.at == i
    {
        format!(
            "Before this solve, {:.3}% used equal choices and {:.3}% had fewer than eight updates.",
            prev.fallback * 100.,
            prev.thin * 100.
        )
    } else {
        "The table shows payments just before this move. Folded hands still affect which cards can be dealt.".to_string()
    };
    let help = "Both percentages use this player’s weight for the move before removing other players’ cards. Unobserved hands use equal choices and count in both.";
    let foot = r.with_min_y(at(282.).y);
    paragraph(ui, foot.with_max_y(at(361.).y), &why, TEXT);
    paragraph(ui, r.with_min_y(at(370.).y), help, MUTED);
    readout(ui, foot, "earlier step meaning", || format!("{why} {help}"));
    View::Move(i)
}
