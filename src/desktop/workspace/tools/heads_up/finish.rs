use super::{SEAT, action_name, bb, decision, grid, percent};
use crate::desktop::{model::class, paint::*};
use eframe::egui::*;
use wsolver::table::{Action, Node, heads_up::Chart};

pub(super) fn settlement(ui: &Ui, r: Rect, node: Node<'_>, cap: u32, probability: f64, path: &str) {
    let bets = node.bets();
    let (title, summary, detail) = if node.live_mask().count_ones() == 1 {
        let paid = node.settle(&[0, 0]).unwrap();
        let winner = node.live_mask().trailing_zeros() as usize;
        (
            "Fold",
            format!(
                "{} wins {:+} bb net",
                SEAT[winner],
                paid.net[winner] as f64 / 2.
            ),
            "Uncalled chips return to the winner. No board is dealt.",
        )
    } else {
        let title = if bets[0] == cap {
            "All-in called"
        } else {
            "Checkdown with chips behind"
        };
        (
            title,
            format!(
                "Pot {} bb  ·  {} bb left per player",
                bb(bets.iter().sum()),
                bb(cap - bets[0])
            ),
            "Betting ends here. The chart averages every possible board.",
        )
    };
    let at = |y| r.min + vec2(0., y);
    heading(ui, at(17.), title, 20., TEXT);
    label(ui, at(55.), path, 15., MUTED);
    heading(ui, at(98.), &summary, 21., MINT);
    label(ui, at(130.), detail, 15., TEXT);
    let frequency = if probability == 0. {
        "Unreached line  ·  This result is hypothetical.".into()
    } else {
        format!("Line frequency  ·  {} of all deals", percent(probability))
    };
    label(ui, at(162.), &frequency, 15., MUTED);
    readout(
        ui,
        r.with_max_y(r.top() + 35.).with_max_x(r.right() - 152.),
        "chart end",
        || format!("{title}. {path}. {summary}. {detail} {frequency}"),
    );
}

pub(super) fn last_move(
    ui: &Ui,
    r: Rect,
    node: Node<'_>,
    chart: &Chart,
    cap: u32,
    hand: usize,
    action: Action,
) {
    let (i, (_, child)) = node
        .choices()
        .enumerate()
        .find(|(_, (a, _))| *a == action)
        .expect("last legal move");
    let actor = chart.actor;
    let paid = bb(child.bets()[actor] - node.bets()[actor]);
    let name = class(hand);
    let title = format!(
        "{}  ·  {}",
        SEAT[actor],
        action_name(action, cap, node.index() == 0)
    );
    let share = match &chart.classes[hand] {
        Some(row) => format!("{name}  ·  {} of range", percent(row.share)),
        None => format!("{name}  ·  No reach"),
    };
    let pressure = format!("Before  ·  {}", decision::pressure(node, actor, cap));
    let price = decision::price(chart, hand, i);
    let note = if chart.classes[hand].is_some() {
        "Mix at the previous decision. Net EV starts before the blinds."
    } else {
        "No deals support this hand here. No mix or value."
    };
    let y = r.top() + (r.height() * 0.43).clamp(192., 240.);
    let card = rect(r.left() - 6., y, r.width() + 12., 176.);
    ui.painter().rect_filled(card, 9, WELL);
    let x = r.left() + 10.;
    let edge = r.right() - 10.;
    let color = grid::color(action, cap);
    ui.painter()
        .rect_filled(rect(x, y + 15., 4., 22.), 2, color);
    heading(ui, pos2(x + 13., y + 26.), &title, 18., TEXT);
    right(ui, pos2(edge, y + 26.), &share, 15., MINT);
    label(ui, pos2(x, y + 58.), &pressure, 15., MUTED);
    let columns = [
        ("Paid", format!("{paid} bb"), TEXT),
        ("Range mix", price.overall, TEXT),
        (&format!("{name} mix"), price.freq, MINT),
        (&format!("{name} EV (bb)"), price.ev, price.ink),
    ];
    for ((key, value, color), fraction) in columns.iter().zip([0.16, 0.43, 0.7, 1.]) {
        let end = x + (edge - x) * fraction;
        right(ui, pos2(end, y + 93.), key, 14., MUTED);
        right(ui, pos2(end, y + 118.), value, 17., *color);
    }
    label(ui, pos2(x, y + 153.), note, 14., MUTED);
    readout(ui, card, "last preflop move", || {
        let values = columns
            .iter()
            .map(|(k, v, _)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(". ");
        format!("Previous decision. {title}. {share}. {pressure}. {values}. {note}")
    });
}

pub(super) fn study_button(ui: &Ui, r: Rect) -> bool {
    let pos = r.left_bottom() - vec2(0., 40.);
    let hint = "Preview a separate Study with both ranges.";
    label(ui, pos + vec2(186., 20.), hint, 14., MUTED);
    let b = button_response(
        ui,
        Rect::from_min_size(pos, vec2(170., 40.)),
        "Study a flop",
        Some(MINT),
    );
    b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), "Study a flop"));
    ui.ctx()
        .accesskit_node_builder(b.id, |n| n.set_description(hint));
    b.clicked()
}
