use super::super::{
    Data,
    list::{paint_board, percent},
};
use super::inspect::Inspector;
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::{
    Stop,
    navigation::Method,
    postflop::sharing::Mode,
    reports::flops::strategy::{Status, Strategy},
};

pub(super) fn fit(ui: &Ui, r: Rect, text: &str, size: f32, color: Color32) {
    let mut job = text::LayoutJob::simple_singleline(text.into(), bold(size), color);
    job.wrap = epaint::text::TextWrapping::truncate_at_width(r.width());
    let g = ui.painter().layout_job(job);
    if g.elided {
        ui.interact(r, ui.make_persistent_id(("details", text)), Sense::hover())
            .on_hover_text(text);
    }
    ui.painter()
        .galley(r.left_center() - vec2(0., g.size().y / 2.), g, color);
}

pub(super) fn frequency(p: f64) -> String {
    if (p > 0. && p < 0.00001) || (p < 1. && p > 0.999995) {
        percent(p)
    } else {
        format!("{:.3}%", p * 100.)
    }
}

pub(super) fn value(ev: f64) -> String {
    if ev.abs() >= 1e5 || (ev != 0. && ev.abs() < 0.0001) {
        format!("{ev:+.3e}")
    } else {
        format!("{ev:+.4}")
    }
}

pub(super) fn gap(p: f64) -> String {
    if (p > 0. && p < 0.00001) || p >= 1000. {
        format!("{p:.2e}%")
    } else {
        format!("{p:.5}%")
    }
}

pub(super) fn missing(status: &Status, stop: Option<Stop>) -> &str {
    match status {
        Status::Blocked => "Blocked by the ranges",
        Status::Expired => "Time ran out before measurement",
        Status::Cancelled => "Comparison stopped",
        Status::Unreached => "Decision never reached",
        Status::MissingEv => "Missing action EV",
        Status::Failed(reason) if reason.ends_with("bytes, above max_memory_mb") => {
            "Memory limit. Trim ranges or increase memory in Study, then copy again."
        }
        Status::Failed(reason) if reason.contains("MiB budget or node limit") => {
            "Tree too large. Reduce sizes or ranges in Study, then copy again."
        }
        Status::Failed(reason) => reason,
        Status::MissedTarget => match stop {
            Some(Stop::Iterations) => "Iteration limit · provisional reach",
            Some(Stop::Deadline) => "Time limit · provisional reach",
            _ => "Target missed · provisional reach",
        },
        Status::Complete(_) => unreachable!(),
    }
}

pub(super) fn show(
    ui: &mut Ui,
    r: Rect,
    data: &Data,
    picks: &[usize],
    view: &mut super::View,
) -> Option<Inspector> {
    let decision = &view.lines[view.decision];
    let results = view.result.as_mut().and_then(|s| s.as_mut().ok());
    let state = results.as_deref();
    let report = state.map(|s| &s.set.batch().reports[view.decision]);
    let mut focus = state.and_then(|s| s.focus);
    let detail = state.and_then(|s| s.focus.map(|i| &s.groups[i]));
    let grouped = state.filter(|s| !s.groups.is_empty() && detail.is_none());
    panel(ui, r);
    let area = r.shrink2(vec2(12., 8.));
    let p = area.min;
    let reach = p.x + 118.;
    let quality = reach + 92.;
    let start = quality + 96.;
    let ev = area.right() - 181.;
    let step = (ev - start) / decision.actions.len() as f32;
    let at = |i: usize| start + i as f32 * step;
    let y = p.y + 13.;
    let [first, second, third, last] = match grouped {
        Some(s) => [s.heading(), "COMPLETE", "ALL DEALS", "FLOPS"],
        None => ["FLOP  /  CHANCE", "REACH", "GAP  /  POT", "RESULT"],
    };
    for (x, title) in [
        (p.x + 6., first),
        (reach, second),
        (quality, third),
        (ev, "FLOP EV (bb)"),
        (area.right() - 77., last),
    ] {
        heading(ui, pos2(x, y), title, 12., MUTED);
    }
    for (i, a) in decision.actions.iter().enumerate() {
        let title = &a.name;
        let color = a.color;
        let x = at(i);
        let wide = ui
            .painter()
            .layout_no_wrap(title.clone(), bold(14.), color)
            .size()
            .x
            > step - 8.;
        if wide && let Some((verb, amount)) = title.rsplit_once(' ') {
            heading(ui, pos2(x, y - 7.), verb, 12., color);
            heading(ui, pos2(x, y + 7.), amount, 12., color);
        } else {
            heading(ui, pos2(x, y), title, 14., color);
        }
    }
    let mix = |ui: &Ui, y: f32, s: &Strategy| {
        for (i, &f) in s.frequencies.iter().enumerate() {
            let x = at(i);
            let color = decision.actions[i].color;
            let size = if step < 112. { 13. } else { 15. };
            heading(ui, pos2(x, y - 7.), frequency(f), size, TEXT);
            let bar = rect(x, y + 8., step - 18., 6.);
            ui.painter().rect_filled(bar, 3, LINE);
            ui.painter()
                .rect_filled(bar.with_max_x(x + bar.width() * f as f32), 3, color);
        }
        heading(ui, pos2(ev, y), value(s.ev), 15., TEXT);
    };

    let total = area.with_min_y(p.y + 32.).with_max_y(p.y + 78.);
    ui.painter().rect_filled(total, 8, rgb(26, 48, 56));
    let mid = total.left_center() + vec2(8., 0.);
    if let Some(report) = report {
        let count = report
            .rows
            .iter()
            .filter(|r| matches!(r.status, Status::Complete(_)))
            .count();
        let mean = if let Some(group) = detail {
            let escape = ui.is_enabled()
                && !super::practice::repeating(ui)
                && !Popup::is_any_open(ui.ctx())
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if button(ui, rect(mid.x, mid.y - 16., 63., 32.), "Back", None) || escape {
                focus = None;
            }
            let at = mid + vec2(76., 0.);
            heading(ui, at - vec2(0., 9.), &group.title, 15., MINT);
            label(
                ui,
                at + vec2(0., 10.),
                format!("{} of {} complete", group.complete, group.rows.len()),
                13.,
                TEXT,
            );
            label(ui, pos2(quality, mid.y - 9.), "Of all deals", 12., MUTED);
            label(
                ui,
                pos2(quality, mid.y + 10.),
                percent(group.weight),
                13.,
                TEXT,
            );
            &group.mean
        } else {
            heading(ui, mid, "Weighted mix", 16., MINT);
            let covered = format!("{count} of {} complete", picks.len());
            label(ui, mid + vec2(116., 0.), covered, 14., TEXT);
            &report.mean
        };
        if let Some(mean) = mean {
            mix(ui, mid.y, mean);
        } else {
            let no_mix = "No complete flops at this decision";
            heading(ui, pos2(start, mid.y), no_mix, 15., GOLD);
        }
    } else {
        let hint = "Run once to compare every decision.";
        heading(ui, mid, hint, 16., MINT);
        let stop = "Use Next or ← → to switch, then Inspect for the details.";
        label(ui, mid + vec2(390., 0.), stop, 14., TEXT);
    }
    let list = area.with_min_y(total.bottom() + 5.);
    let mut child = ui.new_child(UiBuilder::new().max_rect(list).id_salt((
        "flop report",
        &decision.title,
        first,
        detail.map(|g| &g.title),
    )));
    child.shrink_clip_rect(list);
    child.spacing_mut().item_spacing.y = 0.;
    child.spacing_mut().scroll.floating = false;
    child.spacing_mut().scroll.bar_width = 6.;
    let height = (list.height() / 5.).floor().clamp(56., 74.);
    let mut inspect = None;
    let mut jump =
        report.is_some() && !super::practice::repeating(ui) && super::shortcut(ui, Key::I);
    let mut focus_row = |b: &Response| {
        // The previous modal layer blocks focus for one pass after dismissal.
        if b.sense.is_focusable()
            && (view.return_to == Some(b.id) || (jump && list.contains_rect(b.rect)))
        {
            b.request_focus();
            view.return_to = None;
            jump = false;
        }
    };
    let rows = match (grouped, detail) {
        (Some(s), _) => s.groups.len(),
        (_, Some(g)) => g.rows.len(),
        _ => picks.len(),
    };
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(&mut child, height, rows, |ui, visible| {
            for i in visible {
                let (_, tile) = ui.allocate_space(vec2(list.width() - 8., height));
                let y = tile.center().y;
                if i % 2 == 1 {
                    ui.painter().rect_filled(tile, 8, WELL);
                }
                let launch = rect(area.right() - 86., y - 16., 74., 32.);
                if let Some((s, report)) = grouped.zip(report) {
                    let g = &s.groups[i];
                    let line = ui.new_child(UiBuilder::new().id_salt(&g.title).max_rect(tile));
                    g.labels(ui, pos2(p.x + 6., y), reach, quality, report);
                    if let Some(mean) = &g.mean {
                        mix(ui, y, mean);
                    } else {
                        label(ui, pos2(start, y), "No complete flops", 14., GOLD);
                    }
                    let b = button_response(&line, launch, "View", None);
                    b.widget_info(|| {
                        WidgetInfo::labeled(Role::Button, b.enabled(), format!("View {}", g.title))
                    });
                    focus_row(&b);
                    if b.clicked() {
                        focus = Some(i);
                    }
                    continue;
                }
                let index = detail.map_or(i, |g| g.rows[i]);
                let row = report.map(|s| &s.rows[index]);
                let flop = &data.catalog.boards[picks[index]];
                let line = ui.new_child(UiBuilder::new().id_salt(flop.cards).max_rect(tile));
                paint_board(ui, tile.with_min_y(y - 30.).with_max_y(y + 18.), flop);
                let chance = pos2(p.x + 6., y + 18.);
                label(ui, chance, percent(flop.probability), 12., MUTED);
                let Some(row) = row else {
                    if flop.mass == 0. {
                        label(ui, pos2(reach, y), "Blocked by the ranges", 14., GOLD);
                    }
                    continue;
                };
                if let Some(prob) = row.line_probability {
                    label(ui, pos2(reach, y), percent(prob), 13., TEXT);
                }
                if let Some(m) = &row.measurement {
                    let color = if m.stopped == Stop::Target {
                        MUTED
                    } else {
                        GOLD
                    };
                    if let Some(Method::Compact(info)) =
                        state.and_then(|s| s.set.batch().runs[index].method)
                    {
                        let storage = if info.storage == Mode::Suits {
                            "Shared suits"
                        } else {
                            "No sharing"
                        };
                        label(ui, pos2(quality, y - 9.), gap(m.gap_pct), 14., color);
                        label(ui, pos2(quality, y + 10.), storage, 12., MUTED);
                    } else {
                        label(ui, pos2(quality, y), gap(m.gap_pct), 14., color);
                    }
                }
                let b = button_response(&line, launch, "Inspect", None);
                b.widget_info(|| {
                    WidgetInfo::labeled(
                        Role::Button,
                        b.enabled(),
                        format!("Inspect {}", card_names(&flop.cards)),
                    )
                });
                focus_row(&b);
                if b.clicked() {
                    inspect = Some(Inspector::new(index, b.id));
                }
                match &row.status {
                    Status::Complete(strategy) => mix(ui, y, strategy),
                    other => {
                        let text = missing(other, row.measurement.as_ref().map(|m| m.stopped));
                        let cell = rect(start, y - 14., area.right() - start - 97., 28.);
                        fit(&line, cell, text, 14., GOLD);
                        if let Status::Failed(reason) = other
                            && reason != text
                        {
                            line.interact(cell, line.make_persistent_id("budget"), Sense::hover())
                                .on_hover_text(reason);
                        }
                    }
                }
            }
        });
    if let Some(s) = results
        && s.focus != focus
    {
        s.focus = focus;
        ui.ctx().request_discard("Inspect texture boards");
    }
    inspect
}
