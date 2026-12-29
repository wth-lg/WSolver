use super::super::practice::{cards, repeating};
use super::{Comparison, ENTRY, values};
use crate::desktop::paint::*;
use eframe::egui::*;

const STEPS: [&str; 4] = [
    "Button faces a bet",
    "Big blind acts first",
    "Button after a check",
    "Big blind faces a bet",
];
const BACK: &str = "Back to Ready cash";

pub(in super::super) fn show(ui: &mut Ui, r: Rect, state: Option<&mut Comparison>) {
    let p = r.min;
    let at = |x, y| p + vec2(x, y);
    let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    heading(ui, at(0., 20.), ENTRY, 26., TEXT);
    let back = button_response(ui, area(710., 0., 180., 39.), BACK, None);
    back.widget_info(|| WidgetInfo::labeled(Role::Button, true, BACK));
    if back.clicked() && !repeating(ui) {
        ui.close();
        return;
    }
    let Some(state) = state else {
        let msg = "Checking four saved flops against the preflop chart…";
        label(ui, at(0., 87.), msg, 17., MUTED);
        readout(ui, r, "cash comparing", || msg.to_owned());
        return;
    };
    let pre = if state.pot == 5. {
        "Button raises to 2.5 bb, big blind calls"
    } else {
        "Button limps, big blind checks"
    };
    let title = format!("20 bb   /   {pre}   /   Pot {} bb", state.pot);
    label(ui, at(205., 20.), &title, 15., MUTED);
    readout(ui, area(0., 0., 705., 40.), "cash preflop", || {
        format!("{ENTRY}. {title}")
    });
    let focus = std::mem::take(&mut state.focus);
    for (i, name) in STEPS.into_iter().enumerate() {
        let active = state.active == i;
        let resp = keyed_button(
            ui,
            area(225. * i as f32, 58., 215., 40.),
            name,
            active.then_some(BLUE),
            ("cash path", i),
        );
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, name));
        if active && focus {
            resp.request_focus();
        }
        if !active && resp.clicked() && !repeating(ui) {
            state.active = i;
            ui.ctx().request_discard("Compare another decision");
            return;
        }
    }
    let report = state
        .data
        .report(state.paths[state.active], |_| true)
        .expect("validated path");
    let (a, ac) = action(&report.actions[0].1, 0);
    let (b, bc) = action(&report.actions[1].1, 1);
    let total = report
        .rows
        .iter()
        .filter_map(values)
        .map(|v| v.0)
        .sum::<f64>();
    let count = report.rows.iter().filter_map(values).count();
    let ev = report.mean.as_ref().map(|m| format!("{:.3} bb", m.ev));
    let freq = report.mean.as_ref().map(|m| pct(m.frequencies[1]));
    let actor = if report.player == 0 {
        "Big blind"
    } else {
        "Button"
    };
    for (i, (caption, n, color)) in [
        (format!("{b} bb  ·  By reach"), freq, bc),
        (
            "Equal average".into(),
            (count != 0).then(|| pct(total / count as f64)),
            TEXT,
        ),
        (format!("{actor} EV"), ev, TEXT),
        (
            "Flop coverage".into(),
            Some(format!("{:.5}%", report.covered_mass * 100.)),
            GOLD,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let x = i as f32 * 225.;
        let tile = area(x, 115., 215., 81.);
        ui.painter().rect_filled(tile, 10, WELL);
        label(ui, at(x + 15., 136.), &caption, 15., MUTED);
        let value = n.as_deref().unwrap_or("—");
        heading(ui, at(x + 15., 168.), value, 25., color);
        readout(ui, tile, ("flop stat", i), || format!("{caption}. {value}"));
    }
    let call = matches!(state.active, 0 | 3);
    let info = if call {
        format!(
            "The bet is {} bb. Reach shows how often play gets here on each flop.",
            state.pot / 2.
        )
    } else if state.active == 1 {
        "The big blind always acts first. Only the chance of each flop affects its weight here."
            .into()
    } else {
        "Reach shows how often the big blind checks. The button can then check or bet half pot."
            .into()
    };
    label(ui, at(0., 222.), &info, 16., TEXT);
    readout(ui, area(0., 201., 890., 40.), "cash explanation", || {
        info.clone()
    });
    label(ui, at(14., 261.), "Flop", 14., MUTED);
    for (x, title, col) in [
        (220., "Reach", MUTED),
        (335., "Weight", MUTED),
        (477., &a, ac),
        (717., &b, bc),
        (862., "EV (bb)", MUTED),
    ] {
        right(ui, at(x, 261.), title, 14., col);
    }
    for (i, row) in report.rows.iter().enumerate() {
        let y = 279. + 61. * i as f32;
        let tile = area(0., y, 890., 55.);
        ui.painter().rect_filled(tile, 8, WELL);
        let board = &state.boards[i];
        cards(ui, at(14., y + 8.), board, 28.);
        let Some((freq, ev)) = values(row) else {
            let msg = "No measured strategy at this decision";
            label(ui, at(165., y + 28.), msg, 16., MUTED);
            readout(ui, tile, ("no row", i), || {
                format!("{}. {msg}", card_names(board))
            });
            continue;
        };
        let reach = row.line_probability.unwrap();
        let share = row.flop.probability * reach / report.reached_mass;
        let ev = format!("{ev:.3}");
        for (x, s, col) in [
            (220., pct(reach), TEXT),
            (335., pct(share), TEXT),
            (477., pct(1. - freq), ac),
            (717., pct(freq), bc),
            (862., ev.clone(), TEXT),
        ] {
            right(ui, at(x, y + 28.), s, 16., col);
        }
        let strip = area(495., y + 22., 135., 11.);
        ui.painter().rect_filled(strip, 3, ac);
        if freq > 0. {
            let split = strip.right() - strip.width() * freq as f32;
            ui.painter().rect_filled(strip.with_min_x(split), 3, bc);
        }
        readout(ui, tile, ("cash strategy", i), || {
            format!(
                "{}. Reach {}. Weight {}. {a} {}. {b} {}. EV {ev} big blinds.",
                card_names(board),
                pct(reach),
                pct(share),
                pct(1. - freq),
                pct(freq)
            )
        });
    }
    let why =
        "Weight combines flop chance and reach. The equal average counts each measured flop once.";
    let scope = format!(
        "{count} of 22,100 flops  ·  Coverage uses the preflop chart. These examples describe only the saved boards."
    );
    label(ui, at(0., 548.), why, 15., TEXT);
    label(ui, at(0., 578.), &scope, 15., MUTED);
    readout(ui, area(0., 528., 890., 68.), "report scope", || {
        format!("{why} {scope}")
    });
}

fn pct(p: f64) -> String {
    format!("{:.2}%", 100. * p)
}
