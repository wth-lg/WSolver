use super::*;
use results::number;
use solve::Run;
use wsolver::{Stop, postflop::sharing::Mode};

pub(super) struct Methods(pub [Schedule; 2]);

impl Default for Methods {
    fn default() -> Self {
        Self([Schedule::Stock, Schedule::DcfrPlus])
    }
}

impl Methods {
    pub fn controls(&mut self, ui: &mut Ui, r: Rect, pair: bool) -> bool {
        let previous = self.0.map(schedule_name);
        if pair {
            let width = (r.width() - 6.) / 2.;
            for (i, title) in ["First method", "Second method"].into_iter().enumerate() {
                let x = r.left() + i as f32 * (width + 6.);
                label(ui, pos2(x, r.top() + 12.), title, 14., MUTED);
                let area = rect(x, r.top() + 28., width, 34.);
                let mut row = ui.new_child(UiBuilder::new().max_rect(area));
                row.visuals_mut().widgets.inactive.weak_bg_fill = WELL;
                row.spacing_mut().interact_size.y = area.height();
                ComboBox::from_id_salt(title)
                    .width(width)
                    .selected_text(RichText::new(previous[i]).strong().size(15.))
                    .show_ui(&mut row, |ui| {
                        for method in SCHEDULES {
                            let name = schedule_name(method);
                            ui.add_enabled_ui(name != schedule_name(self.0[1 - i]), |ui| {
                                if ui.selectable_label(name == previous[i], name).clicked() {
                                    self.0[i] = method;
                                }
                            });
                        }
                    });
            }
        } else {
            let step = (r.width() + 6.) / 3.;
            for (i, method) in SCHEDULES.into_iter().enumerate() {
                let name = schedule_name(method);
                let active = (previous[0] == name).then_some(BLUE);
                let cell = rect(
                    r.left() + (i % 3) as f32 * step,
                    r.top() + 37. * (i / 3) as f32,
                    step - 6.,
                    32.,
                );
                if button(ui, cell, name, active) {
                    if name == previous[1] {
                        self.0.swap(0, 1);
                    }
                    self.0[0] = method;
                }
            }
        }
        self.0.map(schedule_name) != previous
    }
}

impl Lab {
    pub(super) fn method_results(&self, ui: &mut Ui, area: Rect) {
        panel(ui, area);
        let r = area.shrink(18.);
        let p = r.min;
        let runs = &self.trace.runs;
        let names = self.methods.0.map(schedule_name);
        heading(ui, p + vec2(0., 12.), "Compare methods", 21., TEXT);
        if let Some(error) = &self.error {
            paragraph(ui, r.with_min_y(p.y + 50.), error, CORAL);
            return;
        }
        let status = if self.job.as_ref().is_some_and(Job::stopping) {
            "Stopping…"
        } else if self.job.is_some() {
            match runs.iter().filter(|run| run.started.is_some()).count() {
                0 => "Preparing…",
                1 => "Running 1 of 2",
                _ => "Running 2 of 2",
            }
        } else if runs
            .iter()
            .any(|run| matches!(run.finished, Some((_, Err(_)))))
        {
            "Comparison incomplete"
        } else if runs[1].finished.is_some() {
            "One run each · times vary"
        } else {
            "Same game · independent runs"
        };
        right(ui, r.right_top() + vec2(0., 13.), status, 14., MUTED);
        label(
            ui,
            p + vec2(0., 43.),
            "Average strategy gap  ·  Lower leaves less room to improve  ·  Wall time includes setup",
            15.,
            TEXT,
        );
        let width = (r.width() - 12.) / 2.;
        for (i, run) in runs.iter().enumerate() {
            let card = rect(p.x + (width + 12.) * i as f32, p.y + 67., width, 154.);
            column(ui, card, self.methods.0[i], run, i);
        }
        if runs[0].started.is_none() {
            let steps = [
                (
                    "Run both in order",
                    "Each starts fresh with the same round, time and memory limits. Press Enter in a limit field or choose Run both.",
                ),
                (
                    "Check the target",
                    "The gap averages what each player could gain by responding perfectly to the other’s strategy, as a share of the starting pot.",
                ),
                (
                    "Compare opening play",
                    "See how often the first player checks or bets across legal deals. Times vary with the load on this Mac.",
                ),
            ];
            for (i, (title, text)) in steps.into_iter().enumerate() {
                let y = p.y + 251. + (r.height() - 250.) / 3. * i as f32;
                heading(ui, pos2(p.x, y), title, 16., MINT);
                paragraph(ui, r.with_min_y(y + 15.), text, MUTED);
            }
            return;
        }
        let rounds = runs
            .iter()
            .filter_map(|v| v.points.last())
            .map(|v| v.iterations)
            .max();
        let Some(rounds) = rounds else {
            label(
                ui,
                p + vec2(0., 255.),
                "No complete measurements",
                16.,
                MUTED,
            );
            return;
        };
        let target = self.trace.target;
        let chart = rect(
            p.x,
            p.y + 262.,
            r.width(),
            (r.height() - 425.).clamp(90., 320.),
        );
        label(
            ui,
            pos2(p.x, p.y + 242.),
            format!("Gap by round  ·  log scale  ·  through round {rounds}"),
            14.,
            MUTED,
        );
        right(
            ui,
            pos2(r.right(), p.y + 242.),
            format!("Target  {}% pot", results::goal(target)),
            14.,
            GOLD,
        );
        results::plot(ui, chart, runs, target.into());
        openings(ui, r.with_min_y(chart.bottom() + 13.), names, runs);
    }
}

fn column(ui: &Ui, r: Rect, method: Schedule, run: &Run, i: usize) {
    ui.painter().rect_filled(r, 10, WELL);
    let r = r.shrink(13.);
    let p = r.min;
    let color = [MINT, BLUE][i];
    heading(
        ui,
        p + vec2(0., 10.),
        format!("{}  ·  {}", i + 1, schedule_name(method)),
        18.,
        color,
    );
    let (status, tint) = match &run.finished {
        Some((_, Ok(result))) => match result.stop {
            Stop::Target => ("Target met", MINT),
            Stop::Iterations => ("Round limit · missed", GOLD),
            Stop::Deadline => ("Time limit · missed", GOLD),
        },
        Some((_, Err(_))) => ("Failed", CORAL),
        None if run.started.is_none() => ("Waiting", MUTED),
        None if run.points.is_empty() => ("Preparing…", BLUE),
        None => ("Training", BLUE),
    };
    right(ui, r.right_top() + vec2(0., 10.), status, 14., tint);
    let Some(start) = run.started else {
        paragraph(
            ui,
            r.with_min_y(p.y + 47.),
            match method {
                Schedule::Stock => {
                    "The reference method. Later rounds count more in the average strategy."
                }
                Schedule::Dcfr => {
                    "Discounts earlier play using a different weighting curve from Stock."
                }
                Schedule::Hs15 | Schedule::Hs30 => {
                    "Adjusts the weight of past play as the planned round limit approaches. HS-30 discounts early play more strongly."
                }
                Schedule::CfrPlus => {
                    "Resets negative regrets to zero. Each round’s weight grows in proportion to its round number."
                }
                Schedule::DcfrPlus => {
                    "Resets negative regrets to zero and discounts earlier positive regrets."
                }
            },
            MUTED,
        );
        return;
    };
    let elapsed = run
        .finished
        .as_ref()
        .map_or_else(|| start.elapsed(), |(t, _)| *t);
    let time = if elapsed.as_secs() > 0 {
        format!("{:.3} s", elapsed.as_secs_f64())
    } else if elapsed.as_micros() < 10 {
        "<0.01 ms".into()
    } else {
        format!("{:.2} ms", elapsed.as_secs_f64() * 1000.)
    };
    if let Some((_, Err(msg))) = &run.finished {
        let msg = msg.replace(
            "above max_memory_mb",
            "above the memory limit. Try smaller ranges or raise the limit.",
        );
        paragraph(
            ui,
            r.with_min_y(p.y + 33.),
            format!("After {time} · {msg}"),
            CORAL,
        );
        return;
    }
    let at = |y| pos2(p.x, p.y + y);
    if let Some(last) = run.points.last() {
        heading(
            ui,
            at(46.),
            format!("Gap  {}% pot", number(last.exploitability_pct, 6)),
            21.,
            TEXT,
        );
        label(
            ui,
            at(77.),
            format!("Round  {}", last.iterations),
            14.,
            TEXT,
        );
    } else {
        label(ui, at(46.), "No measurement yet", 15., MUTED);
    }
    right(
        ui,
        pos2(r.right(), p.y + 77.),
        format!("Wall  {time}"),
        14.,
        TEXT,
    );
    if let Some(m) = run.memory {
        let storage = match m.mode {
            Mode::Suits => "Shared",
            Mode::Physical => "Separate",
        };
        label(ui, at(104.), format!("{storage} suits"), 14., MUTED);
        label(
            ui,
            at(125.),
            format!("Learned arrays  {} bytes", bytes(m.learned)),
            14.,
            MUTED,
        );
    }
}

fn openings(ui: &mut Ui, r: Rect, names: [&str; 2], runs: &[Run; 2]) {
    let results = runs
        .each_ref()
        .map(|run| run.finished.as_ref()?.1.as_ref().ok());
    let Some(opening) = results.iter().flatten().next() else {
        return;
    };
    let width = (r.width() - 155.) / 2.;
    let y = r.top() + 12.;
    heading(ui, pos2(r.left(), y), "OOP opening", 16., TEXT);
    for (i, name) in names.into_iter().enumerate() {
        heading(
            ui,
            pos2(r.left() + 145. + i as f32 * width, y),
            name,
            16.,
            [MINT, BLUE][i],
        );
    }
    let area = r.with_min_y(y + 17.).with_max_y(r.bottom() - 25.);
    let mut child = ui.new_child(UiBuilder::new().max_rect(area));
    child.shrink_clip_rect(area);
    child.spacing_mut().item_spacing.y = 0.;
    let step = (area.height() / opening.mix.len() as f32).clamp(28., 48.);
    ScrollArea::vertical()
        .id_salt("Opening comparison")
        .show_rows(&mut child, step, opening.mix.len(), |ui, rows| {
            for j in rows {
                let (_, tile) = ui.allocate_space(vec2(area.width() - 10., step));
                let y = tile.center().y;
                let (name, tint) = action(&opening.mix[j].0, j);
                heading(ui, pos2(tile.left(), y), name, 14., tint);
                for (i, result) in results.iter().enumerate() {
                    let x = tile.left() + 145. + i as f32 * width;
                    let Some(run) = result else {
                        label(ui, pos2(x, y), "—", 14., MUTED);
                        continue;
                    };
                    let freq = run.mix[j].1;
                    let bar = rect(x, y - 4., width - 88., 8.);
                    ui.painter().rect_filled(bar, 4, WELL);
                    ui.painter().rect_filled(
                        bar.with_max_x(x + bar.width() * freq as f32),
                        4,
                        [MINT, BLUE][i],
                    );
                    let percent = results::percent(freq);
                    right(ui, pos2(x + width - 12., y), percent, 14., TEXT);
                }
            }
        });
    label(
        ui,
        pos2(r.left(), r.bottom() - 9.),
        "Weighted by legal deals  ·  Sizes in bb  ·  Missed targets are provisional",
        14.,
        MUTED,
    );
}
