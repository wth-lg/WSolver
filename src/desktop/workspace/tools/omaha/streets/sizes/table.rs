use super::super::{super::report::pct, view::shortcut};
use super::{Report, Stop, Verdict, announce, decimal, name, percentages, prices};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::equity::omaha::{deals::Seat, postflop::sizing::Interval};

fn span(v: Interval, signed: bool) -> String {
    // Keep the entire unrounded interval in view.
    let low = (100. * v.low).floor() / 100.;
    let high = (100. * v.high).ceil() / 100.;
    let value = |v: f64| {
        if v == 0. {
            "0.00".to_owned()
        } else if signed {
            format!("{v:+.2}")
        } else {
            format!("{v:.2}")
        }
    };
    format!("{} to {}", value(low), value(high))
}

/// One scale for the entire report. The short line across each dot
/// covers the response interval. The vertical tick is the current EV.
struct Plot {
    scale: Interval,
    current: Option<f64>,
}

impl Plot {
    fn new(report: &Report) -> Self {
        let mut scale = Interval {
            low: 0.,
            high: 0.01,
        };
        for v in (0..report.rows.len()).filter_map(|i| report.interval(i)) {
            scale.low = scale.low.min(v.low);
            scale.high = scale.high.max(v.high);
        }
        let original = &report.rows[report.current];
        let current = original
            .result
            .as_ref()
            .ok()
            .map(|m| m.seats[report.seat as usize].ev);
        Self { scale, current }
    }

    fn draw(&self, ui: &Ui, area: Rect, v: Interval, ev: f64, ink: Color32) {
        let p = ui.painter();
        let y = area.center().y;
        let map = |n: f64| {
            pos2(
                area.left()
                    + area.width()
                        * ((n - self.scale.low) / (self.scale.high - self.scale.low)) as f32,
                y,
            )
        };
        p.line_segment(
            [area.left_center(), area.right_center()],
            Stroke::new(3., LINE),
        );
        p.line_segment(
            [map(0.), map(ev)],
            Stroke::new(3., ink.gamma_multiply(0.65)),
        );
        if let Some(base) = self.current {
            p.vline(map(base).x, y - 8.0..=y + 8., Stroke::new(1., MUTED));
        }
        p.line_segment([map(v.low), map(v.high)], Stroke::new(7., ink));
        p.circle_filled(map(ev), 4., ink);
    }
}

fn page(ui: &Ui, r: Rect, count: usize, selected: &mut usize) -> std::ops::Range<usize> {
    let h = r.height() - 203.;
    if h / count as f32 >= 34. {
        right(
            ui,
            r.right_top() + vec2(0., 42.),
            "Select a row  ·  Up / Down",
            13.,
            MUTED,
        );
        return 0..count;
    }
    // Keep the selected row in view, including a joint menu after the singles.
    let split = count.div_ceil(2);
    let first = *selected < split;
    let y = r.top() + 24.;
    let (target, caption, key, range) = if first {
        (split, "Next", Key::PageDown, 0..split)
    } else {
        (0, "Previous", Key::PageUp, split..count)
    };
    let span = format!("{}–{} of {count}", range.start + 1, range.end);
    let number = rect(r.right() - 211., y, 92., 32.);
    right(ui, number.right_center(), &span, 14., TEXT);
    readout(ui, number, "page", || format!("Showing games {span}."));
    if button(ui, rect(r.right() - 107., y, 107., 32.), caption, None) || shortcut(ui, key) {
        *selected = target;
        ui.ctx().request_discard("Page through sizes");
    }
    range
}

pub(super) fn results(ui: &Ui, r: Rect, report: &Report, selected: &mut usize, all: bool) {
    let best = report.verdict();
    let (summary, color) = match best {
        Verdict::Best(i) => (
            format!(
                "{} leads the tested games",
                name(&report.rows[i].candidate, all)
            ),
            MINT,
        ),
        Verdict::Overlap if all => ("Several menus are close".into(), TEXT),
        Verdict::Overlap => ("Too close to pick one bet".into(), TEXT),
        Verdict::Provisional => ("Goal missed · no recommendation".into(), GOLD),
        Verdict::Incomplete => ("Incomplete · no recommendation".into(), GOLD),
    };
    heading(ui, r.min + vec2(0., 14.), &summary, 21., color);
    let seat = ["OOP", "IP"][report.seat as usize];
    let detail = if all {
        format!("{seat} chips from the start  ·  One game per row")
    } else {
        format!("{seat} expected chips from the start of each game")
    };
    label(ui, r.min + vec2(0., 42.), &detail, 15., MUTED);
    let last = report.rows.len() - 1;
    let next = if shortcut(ui, Key::ArrowUp) {
        Some(selected.saturating_sub(1))
    } else if shortcut(ui, Key::ArrowDown) {
        Some((*selected + 1).min(last))
    } else if shortcut(ui, Key::Home) {
        Some(0)
    } else if shortcut(ui, Key::End) {
        Some(last)
    } else {
        None
    };
    if let Some(index) = next {
        ui.memory_mut(|m| m.move_focus(FocusDirection::None));
        *selected = index;
    }
    let rows = page(ui, r, report.rows.len(), selected);
    announce(ui, r.with_max_y(r.top() + 55.), || {
        format!("{summary}. {detail}. Use Up or Down to select a row.")
    });

    let x = |f: f32| r.left() + f * r.width();
    let top = r.top() + 87.;
    let height = ((r.height() - 203.) / rows.len() as f32).min(61.);
    for (offset, title) in [
        (0.02, "Open"),
        (0.28, "Bet rate"),
        (0.41, "EV  ·  chips"),
        (0.54, "vs. current"),
        (0.73, "Gap / pot"),
        (0.87, "Finish"),
    ] {
        label(ui, pos2(x(offset), top - 16.), title, 13., MUTED);
    }
    let plot = Plot::new(report);
    for i in rows.clone() {
        let row = &report.rows[i];
        let area = rect(
            r.left(),
            top + (i - rows.start) as f32 * height,
            r.width(),
            height - 4.,
        );
        let y = area.center().y;
        let b = hit(ui, area, ("size", i));
        if next == Some(i) {
            b.request_focus();
        }
        if b.clicked() && i != *selected {
            *selected = i;
            ui.ctx().request_discard("Inspect Omaha size");
        }
        let active = *selected == i;
        let winner = best == Verdict::Best(i);
        let ink = if winner { MINT } else { BLUE };
        let fill = if active {
            if winner {
                rgb(24, 57, 61)
            } else {
                rgb(35, 52, 79)
            }
        } else if b.hovered() {
            rgb(36, 45, 61)
        } else {
            WELL
        };
        ui.painter().rect_filled(area, 7, fill);
        if active || b.has_focus() {
            outline(ui, area, 7, if b.has_focus() { TEXT } else { ink });
        }
        let value = name(&row.candidate, all);
        let tag = if i == report.current { "Current" } else { "" };
        heading(
            ui,
            pos2(x(0.02), y),
            &value,
            if value.len() > 10 { 13. } else { 15. },
            if winner { MINT } else { TEXT },
        );
        if !tag.is_empty() {
            right(ui, pos2(x(0.264), y), tag, 12., BLUE);
        }
        let metrics = match &row.result {
            Ok(m) => {
                let rate = m.bet_fraction.map_or_else(|| "—".into(), pct);
                let ev = m.seats[report.seat as usize].ev;
                let gap = format!("{}%", decimal(m.gap_pct, 4));
                let (stop, col) = match m.stopped {
                    Stop::Terminal => ("Fixed", MUTED),
                    Stop::Target => ("Goal met", MINT),
                    Stop::Iterations => ("Rounds", GOLD),
                    Stop::Deadline => ("Time", GOLD),
                };
                if let Some(v) = report.interval(i) {
                    plot.draw(ui, rect(x(0.54), y - 9., r.width() * 0.16, 18.), v, ev, ink);
                }
                label(ui, pos2(x(0.28), y), &rate, 14., TEXT);
                heading(ui, pos2(x(0.41), y), format!("{ev:.3}"), 14., TEXT);
                label(ui, pos2(x(0.73), y), &gap, 14., MUTED);
                label(ui, pos2(x(0.87), y), stop, 14., col);
                format!(
                    "Bet rate {rate}. EV {ev:.3} chips. Gap {gap}. {stop}. {} rounds.",
                    m.iterations
                )
            }
            Err(e) => {
                label(
                    ui,
                    pos2(x(0.28), y),
                    "Could not solve · select to see why",
                    14.,
                    GOLD,
                );
                e.clone()
            }
        };
        b.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                b.enabled(),
                active,
                format!("{value}. {tag} {metrics}"),
            )
        });
        ui.ctx().accesskit_node_builder(b.id, |node| {
            node.set_selected(active);
            if let Some(v) = report.change(i)
                && i != report.current
            {
                node.set_description(format!(
                    "Change from current game, {} chips.",
                    span(v, true)
                ));
            }
        });
    }
    explain(
        ui,
        r.with_min_y(top + height * rows.len() as f32 + 8.),
        report,
        *selected,
        all,
    );
}

fn explain(ui: &Ui, r: Rect, report: &Report, i: usize, all: bool) {
    let row = &report.rows[i];
    let option = name(&row.candidate, all);
    let m = match &row.result {
        Ok(m) => m,
        Err(reason) => {
            let error = format!("{option} · {reason}");
            paragraph(ui, r, &error, GOLD);
            readout(ui, r, "missing", || error.clone());
            return;
        }
    };
    let Some(value) = report.interval(i) else {
        let msg = "Could not estimate a reliable value for this option.";
        paragraph(ui, r, msg, GOLD);
        readout(ui, r, "missing", || msg.into());
        return;
    };
    let (headline, ink) = if i == report.current {
        (format!("{option} is the current choice"), TEXT)
    } else if let Some(v) = report.change(i) {
        let ink = if matches!(report.verdict(), Verdict::Incomplete | Verdict::Provisional) {
            TEXT
        } else if v.low > 0. {
            MINT
        } else if v.high < 0. {
            GOLD
        } else {
            TEXT
        };
        let current = name(&report.rows[report.current].candidate, all);
        (
            format!(
                "{option} vs {}   ·   {} chips",
                current.to_lowercase(),
                span(v, true)
            ),
            ink,
        )
    } else {
        ("Current value unavailable".into(), GOLD)
    };
    let status = match m.stopped {
        Stop::Terminal => "No decisions".to_owned(),
        Stop::Target => format!("Goal met in {} rounds", m.iterations),
        Stop::Iterations => format!("Round limit at {}", m.iterations),
        Stop::Deadline => format!("Time limit at round {}", m.iterations),
    };
    let terms = if i == 0 {
        "No opening bet".into()
    } else if row.candidate.amounts.len() > 1 {
        format!("Bet {} chips", prices(&row.candidate))
    } else if row.candidate.percentages.len() > 8 {
        format!(
            "Pot %   {}",
            super::super::menus::percentages(&row.candidate.percentages)
        )
    } else {
        format!("From {}", percentages(&row.candidate.percentages))
    };
    let detail = format!("Value range   {} chips   ·   {terms}", span(value, false));
    heading(
        ui,
        r.min + vec2(0., 13.),
        &headline,
        if headline.len() > 45 { 14. } else { 17. },
        ink,
    );
    right(ui, r.right_top() + vec2(0., 13.), &status, 13., MUTED);
    label(ui, r.min + vec2(0., 39.), &detail, 14., TEXT);
    let note = if report.seat == Seat::Oop {
        "The dot shows expected chips for all hands. The range uses each side’s best reply. The tick marks the current game."
    } else {
        "IP’s bet rate only counts hands after a check. Expected chips include OOP bets. The range uses both best replies. The tick marks the current game."
    };
    paragraph(ui, r.with_min_y(r.top() + 58.), note, MUTED);
    readout(ui, r, "selected bet", || {
        format!("{headline}. {status}. {detail}. {note}")
    });
}
