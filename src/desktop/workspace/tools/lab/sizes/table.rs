use super::*;
use wsolver::reports::sizes::Measurement;

fn request(row: &Row) -> String {
    row.percent
        .map_or_else(|| "Current".into(), |p| format!("{p}%"))
}

fn short_request(row: &Row) -> String {
    match row.percent {
        Some(p) if chips(p).len() > 9 => format!("{p:.4e}%"),
        _ => request(row),
    }
}

// Separate games can have closer bets than the engine permits in a single menu.
fn opening(a: &Action, i: usize, rows: &[Row], amount: fn(f32) -> String) -> (String, Color32) {
    let shown = action_with(a, i, amount);
    if rows
        .iter()
        .flat_map(|row| &row.choices)
        .any(|b| b.kind == a.kind && b.amount != a.amount && study_action(b, i).0 == shown.0)
    {
        action(a, i)
    } else {
        shown
    }
}

fn choices(actions: &[Action], rows: &[Row], amount: fn(f32) -> String) -> String {
    actions
        .iter()
        .enumerate()
        .map(|(i, a)| opening(a, i, rows, amount).0)
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(super) fn failure(issue: &Issue) -> &str {
    match issue {
        Issue::Budget => "Total time limit reached",
        Issue::Cancelled => "Cancelled",
        Issue::Failed(msg) => msg,
    }
}

pub(super) fn brief(issue: &Issue) -> &str {
    match issue {
        Issue::Failed(e) if e.contains("max_memory_mb") => "Memory limit exceeded",
        Issue::Failed(_) => "Solve failed · View for details",
        _ => failure(issue),
    }
}

fn openings(ui: &Ui, p: Pos2, row: &Row, rows: &[Row]) {
    let above = p - vec2(0., 9.);
    let below = p + vec2(0., 10.);
    match row.choices.as_slice() {
        [_, a, b] if opening(a, 1, rows, display_chips).0.len() <= 10 => {
            let first = opening(a, 1, rows, display_chips).0;
            let (second, tint) = opening(b, 2, rows, display_chips);
            label(ui, above, format!("Check · {first}"), 13., TEXT);
            label(ui, below, second, 14., tint);
        }
        actions if actions.len() > 2 => {
            label(
                ui,
                p,
                format!("Check + {} bets", actions.len() - 1),
                14.,
                TEXT,
            );
        }
        actions => {
            for (j, a) in actions.iter().enumerate() {
                let (s, c) = opening(a, j, rows, display_chips);
                label(ui, if j == 0 { above } else { below }, s, 14., c);
            }
        }
    }
}

fn interval(ui: &Ui, track: Rect, scale: [f64; 2], m: &Measurement, value: f64, color: Color32) {
    let [low, high] = scale;
    let y = track.center().y;
    let tick = |amount: f64| {
        let fraction = if high > low {
            ((amount - low) / (high - low)) as f32
        } else {
            0.5
        };
        pos2(lerp(track.x_range(), fraction), y - 9.)
    };
    let painter = ui.painter();
    painter.hline(track.x_range(), y - 9., Stroke::new(2., LINE));
    painter.line_segment([tick(m.lower), tick(m.upper)], Stroke::new(5., BLUE));
    painter.circle_filled(tick(value), 4., color);
    let range = format!("{} – {}", number(m.lower, 5), number(m.upper, 5));
    label(ui, pos2(track.left() - 5., y + 10.), range, 12., TEXT);
}

pub(super) fn show(ui: &mut Ui, r: Rect, report: &Report<Method>) -> Option<usize> {
    let seat = report.seat as usize;
    let name = ["OOP", "IP"][seat];
    let (title, tint) = match report.verdict {
        Verdict::Incomplete => ("Incomplete · no preference".into(), GOLD),
        Verdict::Equivalent => ("All requests give the current menu".into(), TEXT),
        Verdict::Overlap => ("No clear lead · intervals too close".into(), BLUE),
        Verdict::Separated(i) => {
            let row = &report.rows[i];
            let leader = match row.choices.as_slice() {
                [_, bet] => opening(bet, 1, &report.rows, display_chips).0,
                _ => format!("{} menu", short_request(row)),
            };
            (format!("{leader} leads in this test"), MINT)
        }
    };
    heading(ui, r.min + vec2(0., 12.), title, 18., tint);
    right(
        ui,
        r.right_top() + vec2(0., 12.),
        format!(
            "{}  ·  {:.3} s",
            method_name(report.options.schedule),
            report.seconds
        ),
        14.,
        MUTED,
    );
    let x = r.left();
    let target = r.right() - 148.;
    let ev = format!("{name} EV");
    for (left, title) in [
        (x + 8., "Request"),
        (x + 95., "Legal openings"),
        (x + 224., &ev),
        (x + 311., "Approx. value (bb)"),
        (target, "Target / gap"),
    ] {
        label(ui, pos2(left, r.top() + 45.), title, 13., MUTED);
    }
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for m in report
        .rows
        .iter()
        .filter_map(|row| row.result.as_ref().ok())
    {
        low = low.min(m.lower).min(m.progress.ev[seat]);
        high = high.max(m.upper).max(m.progress.ev[seat]);
    }
    let list = r.with_min_y(r.top() + 61.).with_max_y(r.bottom() - 52.);
    let height = (list.height() / 5.).floor().clamp(48., 64.);
    let mut child = ui.new_child(UiBuilder::new().max_rect(list));
    child.shrink_clip_rect(list);
    child.spacing_mut().item_spacing.y = 0.;
    child.spacing_mut().scroll.floating = false;
    child.spacing_mut().scroll.bar_width = 6.;
    let mut detail = None;
    ScrollArea::vertical()
        .id_salt("Size results")
        .auto_shrink([false, false])
        .show_rows(&mut child, height, report.rows.len(), |ui, visible| {
            for i in visible {
                let row = &report.rows[i];
                let (_, tile) = ui.allocate_space(vec2(list.width() - 8., height));
                let ui = &mut ui.new_child(UiBuilder::new().id_salt(i).max_rect(tile));
                let y = tile.center().y;
                let leader = report.verdict == Verdict::Separated(row.same_as.unwrap_or(i));
                let color = if leader {
                    MINT
                } else if i == 0 {
                    BLUE
                } else {
                    TEXT
                };
                if i % 2 == 0 {
                    ui.painter().rect_filled(tile, 6, WELL);
                }
                let title = short_request(row);
                let mut top = y;
                if row.same_as.is_some() {
                    top -= 9.;
                    label(ui, pos2(x + 8., y + 10.), "Reused", 13., MUTED);
                }
                heading(ui, pos2(x + 8., top), title, 14., color);
                openings(ui, pos2(x + 95., y), row, &report.rows);
                match &row.result {
                    Ok(m) => {
                        let p = m.progress;
                        let v = p.ev[seat];
                        heading(ui, pos2(x + 224., y), number(v, 5), 14., color);
                        let track = tile.with_min_x(x + 316.).with_max_x(target - 16.);
                        interval(ui, track, [low, high], m, v, color);
                        let (state, c) = match m.stopped {
                            Stop::Target => ("Met", MINT),
                            Stop::Iterations => ("Round cap", GOLD),
                            Stop::Deadline => ("Time cap", GOLD),
                        };
                        label(ui, pos2(target, y - 9.), state, 14., c);
                        label(
                            ui,
                            pos2(target, y + 10.),
                            format!("{}%", number(p.exploitability_pct, 5)),
                            12.,
                            MUTED,
                        );
                    }
                    Err(issue) => {
                        label(ui, pos2(x + 224., y - 9.), "Unmeasured", 14., GOLD);
                        label(ui, pos2(x + 224., y + 10.), brief(issue), 12., MUTED);
                    }
                }
                if button(ui, rect(r.right() - 65., y - 15., 54., 30.), "View", None) {
                    detail = Some(i);
                }
            }
        });
    label(
        ui,
        r.left_bottom() + vec2(0., -32.),
        if low.is_finite() {
            format!(
                "Dots show {name} EV from the start. Blue lines show approximate value intervals."
            )
        } else {
            "No measured games. Choose View to see what stopped each solve.".into()
        },
        14.,
        TEXT,
    );
    label(
        ui,
        r.left_bottom() + vec2(0., -9.),
        if report.verdict == Verdict::Incomplete {
            "Every distinct game must meet the gap target before we compare values.".into()
        } else {
            format!(
                "A lead must clear every other menu by {} bb. Choose View for details.",
                number(report.tolerance, 6)
            )
        },
        14.,
        MUTED,
    );
    detail
}

fn explain(ui: &mut Ui, output: &Output, i: usize) {
    let (current, actions, result, reference, root_mix, seat, method) = match output {
        Output::Addition(report) => return add::explain(ui, report, i),
        Output::Comparison(report) => {
            let row = &report.rows[i];
            if let Some(j) = row.same_as {
                ui.label(format!(
                    "Same legal game as {}. Its result was reused.",
                    request(&report.rows[j])
                ));
            }
            (
                &report.rows[0].choices,
                &row.choices,
                &row.result,
                &report.rows[0].result,
                &row.root_mix,
                report.seat,
                report.options.schedule,
            )
        }
        Output::Advice(report) => {
            let row = &report.rows[i];
            if i != 0 {
                if let Some(loss) = row.loss_bb {
                    ui.strong(format!("Estimated loss   {} bb", simplify::price(loss, 8)));
                    ui.label(format!("Loss compares opposite ends of the two value intervals, with an approximate {} bb rounding margin.", number(report.margin_bb, 7)));
                } else {
                    ui.colored_label(GOLD, "No reliable loss interval for this menu.");
                }
            }
            (
                &report.rows[0].choices,
                &row.choices,
                &row.result,
                &report.rows[0].result,
                &row.root_mix,
                report.seat,
                report.options.schedule,
            )
        }
    };
    let rows = match output {
        Output::Comparison(report) => report.rows.as_slice(),
        Output::Advice(_) | Output::Addition(_) => &[],
    };
    let oop_rows = if seat == Seat::Oop { rows } else { &[] };
    if i != 0 && !current.is_empty() {
        menu_line(ui, ui.visuals().text_color(), |amount| {
            format!("Current (bb)    {}", choices(current, rows, amount))
        });
    }
    if !actions.is_empty() {
        menu_line(ui, MINT, |amount| {
            format!("This game (bb)    {}", choices(actions, rows, amount))
        });
    }
    ui.separator();
    let m = match result {
        Ok(m) => m,
        Err(issue) => {
            let msg = failure(issue).replace("max_memory_mb", "the memory limit");
            ui.colored_label(GOLD, format!("Unmeasured · {msg}"));
            return;
        }
    };
    let p = m.progress;
    let seat = seat as usize;
    let v = p.ev[seat];
    let name = ["OOP", "IP"][seat];
    ui.heading(format!("{name} EV from the start    {} bb", number(v, 8)));
    if i != 0
        && let Ok(reference) = reference
    {
        let delta = v - reference.progress.ev[seat];
        ui.label(format!(
            "Change in measured EV from current    {delta:+.8} bb"
        ));
    }
    ui.label(format!(
        "Approximate value    {} to {} bb",
        number(m.lower, 8),
        number(m.upper, 8)
    ));
    ui.label("The low end is the pot minus the other player's best response. The high end is your best response. Both use the measured strategies and finite precision.");
    let (stop, color) = match m.stopped {
        Stop::Target => ("Target met", MINT),
        Stop::Iterations => ("Round cap · target missed", GOLD),
        Stop::Deadline => ("Time cap · target missed", GOLD),
    };
    ui.colored_label(
        color,
        format!(
            "{stop}    ·    Gap {}% of pot    ·    Round {}",
            number(p.exploitability_pct, 7),
            p.iterations
        ),
    );
    let mode = match m.storage {
        Mode::Suits => "Shared suits",
        Mode::Physical => "Separate suits",
    };
    menu_line(ui, ui.visuals().text_color(), |amount| {
        let mix = root_mix
            .iter()
            .enumerate()
            .map(|(i, (a, f))| {
                let name = opening(a, i, oop_rows, amount).0;
                format!("{name}  {}", results::percent(*f))
            })
            .collect::<Vec<_>>()
            .join("   ·   ");
        format!("OOP opening across legal deals (bb)\n{mix}")
    });
    ui.separator();
    memory_details(
        ui,
        method,
        m.payload_bytes,
        m.physical_payload_bytes,
        m.estimated_bytes,
    );
    ui.label(format!(
        "{mode}   ·   {} s at measurement. Peak app memory can be higher.",
        number(p.seconds, 4)
    ));
    ui.label(if matches!(output, Output::Advice(_)) {
        "Try this menu in a single solve. Restore returns to this report. Study stays unchanged."
    } else {
        "Run this menu again in Solver lab to inspect OOP hands. Study stays unchanged."
    });
}

pub(super) fn details(ctx: &Context, report: &Output, i: usize) -> (bool, bool) {
    let (seat, title, measured) = match report {
        Output::Addition(r) => (r.seat, add::title(&r.rows[i]), add::can_use(r, i)),
        Output::Comparison(r) => (r.seat, request(&r.rows[i]), r.rows[i].result.is_ok()),
        Output::Advice(r) => (r.seat, simplify::title(i), r.rows[i].result.is_ok()),
    };
    let name = ["OOP", "IP"][seat as usize];
    let mut load = false;
    let frame = Frame::new().fill(PANEL).inner_margin(24).corner_radius(15);
    let modal = Modal::new(Id::unique("Size detail"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(510.);
            ui.spacing_mut().item_spacing.y = 9.;
            ui.heading(format!("{name} opening   ·   {title}"));
            ScrollArea::vertical()
                .max_height(500.)
                .show(ui, |ui| explain(ui, report, i));
            ui.horizontal(|ui| {
                if measured && ui.button("Use in single solve").clicked() {
                    load = true;
                }
                if ui.button("Close").clicked() {
                    ui.close();
                }
            });
        });
    (modal.should_close() || load, load)
}
