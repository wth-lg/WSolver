use super::super::practice::{cards, repeating};
use super::order::Column;
use super::{Comparison, ENTRY, values};
use crate::desktop::paint::*;
use eframe::egui::*;

const BACK: &str = "Back to Ready cash";

pub(in super::super) fn show(
    ui: &mut Ui,
    r: Rect,
    mut state: Option<&mut Comparison>,
    loading_practice: bool,
) -> Option<[u8; 3]> {
    if let Some(state) = state.as_deref_mut()
        && state.filters.open()
    {
        state.edit(ui, r);
        return None;
    }
    if let Some(state) = state.as_deref_mut()
        && state.session.is_some()
    {
        state.play(ui, r);
        return None;
    }
    let p = r.min;
    let at = |x, y| p + vec2(x, y);
    let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    let entry = if loading_practice || state.as_deref().is_some_and(|s| s.training) {
        "Cash practice"
    } else {
        ENTRY
    };
    heading(ui, at(0., 20.), entry, 26., TEXT);
    let back = button_response(ui, area(710., 0., 180., 39.), BACK, None);
    back.widget_info(|| WidgetInfo::labeled(Role::Button, true, BACK));
    if back.clicked() && !repeating(ui) {
        ui.close();
        return None;
    }
    let Some(state) = state else {
        let msg = "Checking saved flops and hand ranges…";
        label(ui, at(0., 87.), msg, 17., MUTED);
        readout(ui, r, "cash comparing", || msg.to_owned());
        return None;
    };
    let title = match state.family {
        Some(family) => {
            let first = match family {
                super::Family::BigBlind => "BB",
                super::Family::SmallBlind => "SB",
            };
            format!(
                "100 bb   /   {first} vs BTN   /   Pot {} bb   /   Assumed ranges",
                state.pot
            )
        }
        None => {
            let pre = if state.pot == 5. {
                "Button raises to 2.5 bb, big blind calls"
            } else {
                "Button limps, big blind checks"
            };
            format!("20 bb   /   {pre}   /   Pot {} bb", state.pot)
        }
    };
    label(ui, at(205., 20.), &title, 15., MUTED);
    readout(ui, area(0., 0., 705., 40.), "cash preflop", || {
        format!("{entry}. {title}")
    });
    let focus = std::mem::take(&mut state.focus);
    let steps = [
        "Button faces a bet".into(),
        format!("{} acts first", state.first()),
        "Button after a check".into(),
        format!("{} faces a bet", state.first()),
    ];
    for (i, name) in steps.iter().enumerate() {
        let name = name.as_str();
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
            state.copied_until = 0.;
            ui.ctx().request_discard("Compare another decision");
            return None;
        }
    }
    if state.training {
        return state.setup(ui, r);
    }
    let mut report = state
        .data
        .report(state.paths[state.active], |f| {
            state.filters.current.matches(f)
        })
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
    let ev = report.mean.as_ref().map(|m| {
        let value = if state.order.equal {
            report
                .rows
                .iter()
                .filter_map(values)
                .map(|v| v.1)
                .sum::<f64>()
                / count as f64
        } else {
            m.ev
        };
        format!("{value:.3} bb")
    });
    let freq = report.mean.as_ref().map(|m| pct(m.frequencies[1]));
    let actor = if report.player == 0 {
        state.first()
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
            (state.filters.scope.chance > 0.).then(|| {
                format!(
                    "{:.5}%",
                    report.covered_mass / state.filters.scope.chance * 100.
                )
            }),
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
        if i < 2 && count > 0 {
            state.order.mode(ui, tile, i, &b, value);
        } else {
            readout(ui, tile, ("flop stat", i), || format!("{caption}. {value}"));
        }
    }
    let info = state.filters.label();
    state.filters.control(ui, area(754., 207., 136., 34.));
    let caption = area(0., 204., 444., 40.);
    super::deal::fit(ui, caption, &info, 16., TEXT);
    readout(ui, caption, "cash filter", || info.clone());
    if count > 0 && state.offer(ui, area(455., 207., 141., 34.)) {
        return None;
    }
    let mut draft = None;
    if report.rows.is_empty() {
        let message = if state.filters.scope.chance == 0. {
            "No possible flops match these filters."
        } else {
            "No saved examples match these filters."
        };
        heading(ui, at(12., 289.), message, 22., TEXT);
        let tip = if state.filters.exact() {
            "Preview a new study below, or clear filters to see saved examples."
        } else {
            "Change the filters or return to all the examples."
        };
        label(ui, at(12., 325.), tip, 16., MUTED);
        readout(ui, area(0., 263., 700., 96.), "no saved flops", || {
            format!("{message} {tip}")
        });
        if button(ui, area(12., 356., 163., 42.), "Clear filters", Some(MINT)) && !repeating(ui) {
            state.filters.clear(ui);
        }
        draft = state.filters.preview(ui, area(0., 431., 890., 94.));
    } else {
        label(ui, at(14., 261.), "Flop", 14., MUTED);
        for (x, title, col, column) in [
            (220., "Reach", MUTED, Column::Reach),
            (335., "Weight", MUTED, Column::Weight),
            (477., &a, ac, Column::First),
            (717., &b, bc, Column::Second),
            (833., "EV (bb)", MUTED, Column::Value),
        ] {
            state
                .order
                .header(ui, area(x - 90., 246., 106., 30.), column, title, col);
        }
        state.order.sort(&mut report.rows);
        state.copy(ui, area(608., 207., 134., 34.), &report);
        for (i, row) in report.rows.iter().enumerate() {
            let y = 279. + 61. * i as f32;
            let tile = area(0., y, 890., 55.);
            ui.painter().rect_filled(tile, 8, WELL);
            let target = state.board(row.flop.cards);
            let board = &target.cards;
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
            let share = state
                .order
                .weight(count, row.flop.probability * reach / report.reached_mass);
            let ev = format!("{ev:.3}");
            for (x, s, col) in [
                (220., pct(reach), TEXT),
                (335., pct(share), TEXT),
                (477., pct(1. - freq), ac),
                (717., pct(freq), bc),
                (833., ev.clone(), TEXT),
            ] {
                right(ui, at(x, y + 28.), s, 16., col);
            }
            let strip = area(495., y + 22., 135., 11.);
            ui.painter().rect_filled(strip, 3, ac);
            if freq > 0. {
                let split = strip.right() - strip.width() * freq as f32;
                ui.painter().rect_filled(strip.with_min_x(split), 3, bc);
            }
            let btn = hit(ui, tile, ("cash strategy", target.row));
            let title = format!("Inspect {}", card_names(board));
            let label = format!(
                "{title}. Reach {}. Weight {}. {a} {}. {b} {}. EV {ev} big blinds.",
                pct(reach),
                pct(share),
                pct(1. - freq),
                pct(freq)
            );
            btn.widget_info(|| WidgetInfo::labeled(Role::Button, true, label.as_str()));
            let end = tile.right_center() - vec2(21., 0.);
            let hot = btn.hovered() || btn.has_focus();
            let stroke = Stroke::new(2., if hot { MINT } else { MUTED });
            for dy in [-5., 5.] {
                ui.painter()
                    .line_segment([end + vec2(-5., dy), end], stroke);
            }
            if hot {
                outline(ui, tile, 8, MINT);
            }
            if state.return_to == Some(target.row) {
                state.return_to = None;
                btn.request_focus();
            } else if btn.clicked() && !repeating(ui) {
                state.detail = Some(target);
                state.focus = true;
                ui.ctx().request_discard("Explain a board");
                return None;
            }
        }
    }
    let why = if state.order.equal {
        "Each measured flop counts once for the average and EV. Select By reach to account for how often play gets here."
    } else {
        "Reach is how often play gets here. Weight combines reach and flop chance. Select Equal average to count each flop once."
    };
    let scope = format!(
        "{}  ·  Coverage is the measured share of that chance.",
        state.filters.scope.summary(count)
    );
    label(ui, at(0., 548.), why, 15., TEXT);
    label(ui, at(0., 578.), &scope, 15., MUTED);
    readout(ui, area(0., 528., 890., 68.), "report scope", || {
        format!("{why} {scope}")
    });
    draft
}

fn pct(p: f64) -> String {
    format!("{:.2}%", 100. * p)
}
