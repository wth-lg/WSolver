use super::{action_name, class, decision};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::heads_up::Chart;

pub(super) fn show(ui: &Ui, r: Rect, chart: &Chart, cap: u32, hand: usize, pick: usize) {
    let choices = chart.classes[hand]
        .as_ref()
        .expect("drawn from reached hands")
        .choices();
    let best = (0..choices.len())
        .max_by(|&i, &j| choices[i].ev.total_cmp(&choices[j].ev))
        .unwrap();
    let cost = (choices[best].ev - choices[pick].ev) / 2.;
    let summary = if cost == 0. {
        "EV difference  ·  0 bb".into()
    } else if cost < 0.0001 {
        "Less than 0.0001 bb below the top EV".into()
    } else {
        format!("{cost:.4} bb below the top EV")
    };
    let name = |i: usize| action_name(chart.actions[i], cap, chart.node == 0);
    let top = format!(
        "Highest EV  ·  {}    {} bb",
        name(best),
        decision::price(chart, hand, best).ev
    );
    heading(ui, r.min + vec2(0., 15.), &summary, 22., TEXT);
    label(ui, r.min + vec2(0., 50.), &top, 17., MUTED);
    readout(ui, r.with_max_y(r.top() + 66.), "comparison", || {
        format!("{summary}. {top}.")
    });
    let x = r.left() + 10.;
    let mix = r.left() + r.width() * 0.69;
    let edge = r.right() - 10.;
    let header = r.top() + 91.;
    label(ui, pos2(x, header), "Move", 15., MUTED);
    right(
        ui,
        pos2(mix, header),
        format!("{} mix", class(hand)),
        15.,
        MUTED,
    );
    right(ui, pos2(edge, header), "Net EV (bb)", 15., MUTED);
    let height = ((r.height() - 258.) / choices.len() as f32).min(66.);
    for i in 0..choices.len() {
        let decision::Price { freq, ev, .. } = decision::price(chart, hand, i);
        let y = header + 16. + (i as f32 + 0.5) * height;
        let row = rect(r.left(), y - height * 0.5, r.width(), height);
        let title = name(i);
        let ink = if i == pick {
            ui.painter().rect_filled(row, 8, WELL);
            label(ui, pos2(x + 124., y), "You", 15., MINT);
            MINT
        } else {
            TEXT
        };
        heading(ui, pos2(x, y), &title, 16., ink);
        right(ui, pos2(mix, y), &freq, 16., ink);
        right(ui, pos2(edge, y), &ev, 16., ink);
        readout(ui, row, ("move price", i), || {
            let chosen = if i == pick { "Your choice. " } else { "" };
            format!("{chosen}{title}. Chart frequency {freq}. Net expected value {ev} big blinds.")
        });
    }
    let notes = [
        "Mix shows how often the chart plays each move with this hand.",
        "Even a rare move can be close in value. Small gaps may shift.",
        "EV starts before blinds. Both players follow the chart next.",
        "Every board counts. Betting ends before the flop.",
    ];
    let bottom = header + 16. + choices.len() as f32 * height;
    let note_top = (bottom + 36.).min(r.bottom() - 127.);
    for (i, text) in notes.iter().enumerate() {
        label(
            ui,
            pos2(r.left(), note_top + i as f32 * 21.),
            text,
            14.,
            MUTED,
        );
    }
    readout(
        ui,
        rect(r.left(), note_top - 11., r.width(), 86.),
        "feedback notes",
        || notes.join(" "),
    );
}
