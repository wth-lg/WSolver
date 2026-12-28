use super::{action_name, bb, grid, percent};
use crate::desktop::{model::class, paint::*};
use eframe::egui::*;
use wsolver::table::{Action, Node, heads_up::Chart};

fn signed(ticks: f64) -> String {
    let value = ticks / 2.;
    if value == 0. {
        "0.0000".into()
    } else if value.abs() < 0.00005 {
        format!("{value:+.2e}")
    } else {
        format!("{value:+.4}")
    }
}

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    node: Node<'_>,
    chart: &Chart,
    cap: u32,
    hand: usize,
    path: &str,
) -> Option<(Action, usize)> {
    let x = r.left();
    let y = r.top();
    let edge = r.right();
    let actor = chart.actor;
    let title = if actor == 0 {
        "Button to act · small blind"
    } else {
        "Big blind to act"
    };
    let state = pressure(node, actor, cap);
    let rarity = if chart.probability > 0. && chart.probability < 0.0001 {
        "Rare line"
    } else {
        "Line"
    };
    let line = format!("{rarity}  ·  {} of deals", percent(chart.probability));
    heading(ui, pos2(x, y + 17.), title, 22., TEXT);
    label(ui, pos2(x, y + 55.), path, 15., MUTED);
    heading(ui, pos2(x, y + 88.), &state, 17., TEXT);
    readout(ui, rect(x, y, r.width() - 152., 100.), "chart line", || {
        format!("{title}. {path}. {state}. {line}")
    });

    let name = class(hand);
    let row = chart.classes[hand].as_ref();
    let share = match row {
        Some(v) => format!("{name}  ·  {} of range", percent(v.share)),
        None if chart.mix.is_none() => "Unreached line".into(),
        None => format!("{name}  ·  No reach"),
    };
    let top = y + 132.;
    ui.painter()
        .rect_filled(rect(x - 6., top - 20., r.width() + 12., 40.), 8, WELL);
    heading(ui, pos2(x + 5., top), &share, 16., MINT);
    right(ui, pos2(edge - 5., top), &line, 15., TEXT);
    readout(
        ui,
        rect(x, top - 20., r.width(), 40.),
        "chart class",
        || share.clone(),
    );

    let pay = x + r.width() * 0.428;
    let range = x + r.width() * 0.612;
    let mix = x + r.width() * 0.79;
    let header = top + 46.;
    label(ui, pos2(x, header), "Follow action", 14., MUTED);
    right(ui, pos2(pay, header), "Pay", 14., MUTED);
    right(ui, pos2(range, header), "Range", 14., MUTED);
    right(ui, pos2(mix, header), &name, 14., MINT);
    right(ui, pos2(edge, header), "Net EV", 14., MUTED);
    let height = ((r.height() - 268.) / chart.actions.len() as f32).clamp(40., 59.);
    let mut next = None;
    for (i, (action, child)) in node.choices().enumerate() {
        let cy = header + 14. + height * (i as f32 + 0.5);
        let cost = bb(child.bets()[actor] - node.bets()[actor]);
        let text = action_name(action, cap, node.index() == 0);
        let Price {
            overall,
            freq,
            ev,
            ink,
        } = price(chart, hand, i);
        let b = keyed_button(
            ui,
            rect(x, cy - 17., r.width() * 0.283, 34.),
            &text,
            Some(grid::color(action, cap)),
            ("chart action", node.index(), i),
        );
        b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), &text));
        ui.ctx().accesskit_node_builder(b.id, |n| {
            let detail = if row.is_some() {
                format!("{name} plays this {freq}. Net expected value {ev} big blinds.")
            } else {
                format!("No value available for {name}.")
            };
            let range_text = if chart.mix.is_some() {
                format!("Range {overall}.")
            } else {
                "No range reaches this decision.".into()
            };
            n.set_description(format!("Pay {cost} big blinds now. {range_text} {detail}"));
        });
        if b.clicked() {
            next = Some((action, child.index()));
        }
        if action == Action::Call && node.index() == 0 {
            b.on_hover_text("A limp matches the big blind. The big blind can check or raise.");
        }
        right(ui, pos2(pay, cy), cost, 16., TEXT);
        right(ui, pos2(range, cy), overall, 15., MUTED);
        right(ui, pos2(mix, cy), freq, 16., MINT);
        right(ui, pos2(edge, cy), ev, 16., ink);
    }
    let notes = [
        "Pay is the extra cost now. All amounts are in bb.",
        if row.is_some() {
            "Range includes all hands that reach this decision."
        } else {
            "No deals support this hand here. No mix or value."
        },
        "EV starts before blinds. Both seats follow the chart next.",
    ];
    for (i, text) in notes.iter().enumerate() {
        label(
            ui,
            pos2(x, r.bottom() - 52. + 22. * i as f32),
            text,
            14.,
            MUTED,
        );
    }
    readout(ui, r.with_min_y(r.bottom() - 64.), "chart notes", || {
        notes.join(" ")
    });
    next
}

pub(super) fn pressure(node: Node<'_>, actor: usize, cap: u32) -> String {
    let bets = node.bets();
    format!(
        "Pot {} bb    ·    {} bb to call    ·    {} bb behind",
        bb(bets.iter().sum()),
        bb(bets[1 - actor] - bets[actor]),
        bb(cap - bets[actor])
    )
}

pub(super) struct Price {
    pub overall: String,
    pub freq: String,
    pub ev: String,
    pub ink: Color32,
}

pub(super) fn price(chart: &Chart, hand: usize, i: usize) -> Price {
    let row = chart.classes[hand].as_ref();
    let overall = chart
        .mix
        .as_ref()
        .map_or_else(|| "—".into(), |m| percent(m[i]));
    let (freq, ev, ink) = if let Some(row) = row {
        let choice = row.choices()[i];
        (
            percent(choice.probability),
            signed(choice.ev),
            if choice.ev < 0. { CORAL } else { TEXT },
        )
    } else {
        ("—".into(), "—".into(), MUTED)
    };
    Price {
        overall,
        freq,
        ev,
        ink,
    }
}
