use super::*;
use results::number;
use solve::Run;
use wsolver::{Stop, postflop::sharing::Mode};

const METHODS: [Method; 9] = [
    Method::Standard(Schedule::Stock),
    Method::Standard(Schedule::Hs15),
    Method::Standard(Schedule::Hs30),
    Method::Standard(Schedule::CfrPlus),
    Method::Standard(Schedule::DcfrPlus),
    Method::Standard(Schedule::Dcfr),
    Method::Predictive(Predictive::PcfrPlus),
    Method::Predictive(Predictive::PdcfrPlus),
    Method::Predictive(Predictive::Half),
];

pub(super) struct Methods(pub [Method; 2]);

impl Default for Methods {
    fn default() -> Self {
        Self([Schedule::Stock.into(), Schedule::DcfrPlus.into()])
    }
}

impl Methods {
    pub(super) fn lineup(&self) -> [Method; 9] {
        let mut all = METHODS;
        for (i, m) in self.0.into_iter().enumerate() {
            let at = all.iter().position(|&v| v == m).unwrap();
            all[i..=at].rotate_right(1);
        }
        all
    }

    pub fn controls(&mut self, ui: &mut Ui, r: Rect, comparison: Option<&mut Comparison>) -> bool {
        let pair = comparison.is_some();
        let delayed = match comparison.as_deref() {
            Some(Comparison::Long { wop_first }) => Some(usize::from(!*wop_first)),
            _ => None,
        };
        let original = self.0;
        let previous = original.map(method_name);
        let count = if pair { 2 } else { 1 };
        let width = if pair {
            (r.width() - 64.) / 2.
        } else {
            r.width()
        };
        if pair
            && button(
                ui,
                rect(r.left() + width + 5., r.top(), 54., 34.),
                "Swap",
                None,
            )
        {
            if let Some(Comparison::Long { wop_first }) = comparison {
                *wop_first = !*wop_first;
                return true;
            }
            self.0.swap(0, 1);
        }
        for i in 0..count {
            let area = rect(r.left() + i as f32 * (width + 64.), r.top(), width, 34.);
            if delayed == Some(i) {
                ui.painter().rect_filled(area, 7, WELL);
                ui.painter().text(
                    area.center(),
                    Align2::CENTER_CENTER,
                    "WOP-CFR",
                    FontId::proportional(15.),
                    GOLD,
                );
                readout(ui, area, "delayed trial", || {
                    format!(
                        "Method {}. WOP-CFR, experimental. First average at round 501.",
                        i + 1
                    )
                });
                continue;
            }
            let i = if delayed.is_some() { 0 } else { i };
            let mut row = ui.new_child(UiBuilder::new().max_rect(area));
            row.visuals_mut().widgets.inactive.weak_bg_fill = WELL;
            row.spacing_mut().interact_size.y = area.height();
            let salt = ("Lab method", i);
            // ComboBox hashes its salt once before making its persistent widget ID.
            let open = ComboBox::is_open(ui.ctx(), row.make_persistent_id(IdSalt::new(salt)));
            let menu = ComboBox::from_id_salt(salt)
                .width(width)
                .height(295.)
                .selected_text(RichText::new(previous[i]).strong().size(15.))
                .show_ui(&mut row, |ui| {
                    for method in METHODS {
                        if matches!(method, Method::Predictive(Predictive::PcfrPlus)) {
                            ui.separator();
                            ui.colored_label(MINT, "Local forecasts");
                        }
                        let name = method_name(method);
                        let selected = method == original[i];
                        let choice = ui.selectable_label(selected, RichText::new(name).size(15.));
                        if selected && !open {
                            choice.request_focus();
                        }
                        if choice.clicked() {
                            if method == original[1 - i] {
                                self.0.swap(0, 1);
                            } else {
                                self.0[i] = method;
                            }
                            ui.close();
                            return true;
                        }
                    }
                    false
                });
            if menu.inner == Some(true) {
                menu.response.request_focus();
            }
        }
        if delayed.is_some() {
            label(
                ui,
                r.min + vec2(0., 46.),
                "WOP-CFR starts averaging at round 501.",
                13.,
                GOLD,
            );
            label(
                ui,
                r.min + vec2(0., 63.),
                "Experimental   ·   Learned tables +50%",
                13.,
                MUTED,
            );
            return self.0 != original;
        }
        let active = self.0[..count]
            .iter()
            .any(|m| matches!(m, Method::Predictive(_)));
        let color = if active { MINT } else { MUTED };
        label(
            ui,
            r.min + vec2(0., 46.),
            "PCFR+, PDCFR+ and Half are local forecasts.",
            13.,
            color,
        );
        label(
            ui,
            r.min + vec2(0., 63.),
            "Learned tables +50%  ·  Half is experimental",
            13.,
            color,
        );
        self.0 != original
    }
}

impl Lab {
    pub(super) fn method_results(&mut self, ui: &mut Ui, area: Rect) {
        panel(ui, area);
        let r = area.shrink(18.);
        let p = r.min;
        if self.method_toggle(ui, r) {
            return;
        }
        if self.comparison == Comparison::All {
            self.overview(ui, r);
            return;
        }
        let runs = &self.trace.runs;
        let trials = self.trials();
        let names = trials.map(trial_name);
        let long = self.comparison.long();
        heading(
            ui,
            p + vec2(0., 12.),
            if long {
                "Long trial"
            } else {
                "Compare methods"
            },
            21.,
            TEXT,
        );
        if let Some(error) = &self.error {
            let bounds = r.with_min_y(p.y + 50.);
            readout(ui, bounds, "comparison error", || error.clone());
            paragraph(ui, bounds, error, CORAL);
            return;
        }
        let status = if self.job.is_some() {
            match runs.iter().filter(|run| run.started.is_some()).count() {
                0 => "Preparing…",
                1 => "Running 1 of 2",
                _ => "Running 2 of 2",
            }
        } else if runs
            .iter()
            .any(|run| matches!(run.finished, Some((_, Err(_)))))
        {
            "Incomplete"
        } else if !self.trace.all.is_empty() {
            "From the last 9 runs"
        } else if runs[1].finished.is_some() {
            if r.width() < 655. {
                "One run each"
            } else {
                "One run each · times vary"
            }
        } else {
            "Fresh starts"
        };
        right(ui, r.right_top() + vec2(0., 13.), status, 14., MUTED);
        if let Some(changes) = &self.changes {
            changes.summary(ui, rect(p.x, p.y + 29., r.width(), 30.), names);
        } else {
            label(
                ui,
                p + vec2(0., 43.),
                if long {
                    "WOP-CFR learns for 500 rounds before averaging. Wall time includes every round."
                } else {
                    "Average strategy gap  ·  Lower leaves less room to improve  ·  Wall time includes setup"
                },
                15.,
                TEXT,
            );
        }
        readout(
            ui,
            rect(r.right() - 146., p.y, 146., 24.),
            "comparison status",
            || {
                if self.short_trial() {
                    "This trial needs at least 501 rounds. Change Max rounds or choose Set 3,000 rounds.".into()
                } else {
                    format!(
                        "{status}. Target gap {}% of pot. Times include setup. Missed targets are provisional.",
                        self.draft.target
                    )
                }
            },
        );
        let width = (r.width() - 12.) / 2.;
        for (i, run) in runs.iter().enumerate() {
            let card = rect(p.x + (width + 12.) * i as f32, p.y + 67., width, 154.);
            column(ui, card, trials[i], run, i);
        }
        if runs[0].started.is_none() {
            let steps = if long {
                [
                    if self.short_trial() {
                        (
                            "Allow more rounds",
                            "The current limit ends before the first average. Set 3,000 rounds below or enter at least 501 in Max rounds.",
                        )
                    } else {
                        (
                            "Try the paired river",
                            "Choose Paired river, then Run both. For your own setup, choose Copy Study and allow at least 501 rounds.",
                        )
                    },
                    (
                        "Read the gap",
                        "A smaller gap leaves less room to improve. Compare times only when both methods reach the target.",
                    ),
                    (
                        "Count the rounds",
                        "At round 501, WOP-CFR has just one round in its average. At 1,000, it has 500. Try Swap to reverse the order.",
                    ),
                ]
            } else {
                [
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
                ]
            };
            for (i, (title, text)) in steps.into_iter().enumerate() {
                let y = p.y + 251. + (r.height() - 250.) / 3. * i as f32;
                heading(ui, pos2(p.x, y), title, 16., MINT);
                paragraph(ui, r.with_min_y(y + 15.), text, MUTED);
            }
            return;
        }
        if runs.iter().all(|run| run.points.is_empty()) {
            label(
                ui,
                p + vec2(0., 255.),
                "No complete measurements",
                16.,
                MUTED,
            );
            return;
        }
        let target = self.trace.target;
        let chart = rect(
            p.x,
            p.y + 262.,
            r.width(),
            (r.height() - 425.).clamp(90., 320.),
        );
        label(
            ui,
            pos2(p.x + 148., p.y + 242.),
            "Gap by round  ·  log axes",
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
        self.preview(ui, chart);
        let area = r.with_min_y(chart.bottom() + 13.);
        if self.changes.is_some() {
            let pos = area.min;
            let shortcut = self.hands.is_none()
                && self.inspector.is_none()
                && !self.details
                && !ui.ctx().text_edit_focused()
                && !Popup::is_any_open(ui.ctx())
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::H));
            let badge = Rect::from_min_size(pos + vec2(114., 2.), Vec2::splat(20.));
            outline(ui, badge, 4, LINE);
            ui.painter()
                .text(badge.center(), Align2::CENTER_CENTER, "H", bold(13.), MUTED);
            if button(
                ui,
                Rect::from_min_size(pos - vec2(0., 2.), vec2(108., 28.)),
                "Compare hands",
                None,
            ) || shortcut
            {
                self.hands = Some(hands::Inspector::default());
            }
        }
        openings(ui, area, names, &self.trace.runs, self.changes.is_some());
    }
}

pub(super) fn elapsed(run: &Run, start: std::time::Instant) -> String {
    let elapsed = run
        .finished
        .as_ref()
        .map_or_else(|| start.elapsed(), |(t, _)| *t);
    if elapsed.as_secs() > 0 {
        format!("{:.3} s", elapsed.as_secs_f64())
    } else if elapsed.as_micros() < 10 {
        "<0.01 ms".into()
    } else {
        format!("{:.2} ms", elapsed.as_secs_f64() * 1000.)
    }
}

pub(super) fn status(run: &Run) -> (&'static str, Color32) {
    match &run.finished {
        Some((_, Ok(result))) => match result.stop {
            Stop::Target => ("Target met", MINT),
            Stop::Iterations => ("Round limit · missed", GOLD),
            Stop::Deadline => ("Time limit · missed", GOLD),
        },
        Some((_, Err(_))) => ("Failed", CORAL),
        None if run.started.is_none() => ("Waiting", MUTED),
        None if run.points.is_empty() => ("Preparing…", BLUE),
        None => ("Training", BLUE),
    }
}

fn column(ui: &Ui, r: Rect, method: Trial, run: &Run, i: usize) {
    ui.painter().rect_filled(r, 10, WELL);
    let r = r.shrink(13.);
    let p = r.min;
    let color = [MINT, BLUE][i];
    heading(
        ui,
        p + vec2(0., 10.),
        format!("{}  ·  {}", i + 1, trial_name(method)),
        18.,
        color,
    );
    let (status, tint) = status(run);
    right(ui, r.right_top() + vec2(0., 10.), status, 14., tint);
    readout(ui, r, ("method result", i), || {
        let mut text = format!("Method {}. {}. {status}.", i + 1, trial_name(method));
        if method == Trial::Wop {
            text.push_str(" First average at round 501.");
        }
        if let Some(start) = run.started {
            text.push_str(&format!(" Wall time {}.", elapsed(run, start)));
        }
        if let Some((_, Err(error))) = &run.finished {
            text.push_str(&format!(" {error}"));
        } else if let Some(last) = run.points.last() {
            text.push_str(&format!(
                " Round {}. {} averaged. Gap {}% of pot.",
                last.iterations,
                method.averaged_rounds(last.iterations),
                number(last.exploitability_pct, 6)
            ));
        }
        if let Some(m) = run.memory {
            text.push_str(&format!(
                " Training estimate {} bytes. Learned arrays {} bytes.",
                bytes(m.estimate),
                bytes(m.learned)
            ));
        }
        text
    });
    let Some(start) = run.started else {
        paragraph(
            ui,
            r.with_min_y(p.y + 47.),
            match method {
                Trial::Wop => {
                    "Gives more weight to actions that look profitable. Its forecast of the next round gets weaker over time."
                }
                Trial::Regular(method) => description(method),
            },
            MUTED,
        );
        return;
    };
    let time = elapsed(run, start);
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
        label(
            ui,
            at(46.),
            if method == Trial::Wop {
                "First check at round 501"
            } else {
                "No measurement yet"
            },
            15.,
            MUTED,
        );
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
        label(
            ui,
            at(104.),
            format!("{storage} suits  ·  Est. {} bytes", bytes(m.estimate)),
            14.,
            MUTED,
        );
        label(
            ui,
            at(125.),
            if method == Trial::Wop
                && let Some(last) = run.points.last()
            {
                format!(
                    "{} averaged  ·  {} learned bytes",
                    method.averaged_rounds(last.iterations),
                    bytes(m.learned)
                )
            } else {
                match m.physical {
                    Some(p) if p != m.learned => {
                        format!("Learned  {} of {} bytes", bytes(m.learned), bytes(p))
                    }
                    _ => format!("Learned arrays  {} bytes", bytes(m.learned)),
                }
            },
            14.,
            MUTED,
        );
    }
}

fn description(method: Method) -> &'static str {
    match method {
        Method::Standard(Schedule::Stock) => {
            "The reference method. Later rounds count more in the average strategy."
        }
        Method::Standard(Schedule::Dcfr) => {
            "Discounts earlier play using a different weighting curve from Stock."
        }
        Method::Standard(Schedule::Hs15 | Schedule::Hs30) => {
            "Adjusts the weight of past play as the planned round limit approaches. HS-30 discounts early play more strongly."
        }
        Method::Standard(Schedule::CfrPlus) => {
            "Resets negative regrets to zero. Each round’s weight grows in proportion to its round number."
        }
        Method::Standard(Schedule::DcfrPlus) => {
            "Resets negative regrets to zero and discounts earlier positive regrets."
        }
        Method::Predictive(Predictive::PcfrPlus) => {
            "Uses the latest regret here to forecast the next update. Later rounds carry more weight."
        }
        Method::Predictive(Predictive::PdcfrPlus) => {
            "Discounts past regrets and forecasts the next update. Recent play gets more weight."
        }
        Method::Predictive(Predictive::Half) => {
            "Experimental PCFR+ variant. It halves the forecast signal and keeps the same table size as PCFR+."
        }
    }
}
fn openings(ui: &mut Ui, r: Rect, names: [&str; 2], runs: &[Run; 2], comparable: bool) {
    let results = runs
        .each_ref()
        .map(|run| run.finished.as_ref()?.1.as_ref().ok());
    let Some(opening) = results.iter().flatten().next() else {
        return;
    };
    let width = (r.width() - 155.) / 2.;
    let y = r.top() + 12.;
    if !comparable {
        heading(ui, pos2(r.left(), y), "OOP opening", 16., TEXT);
    }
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
                readout(ui, tile, ("opening frequencies", j), || {
                    let move_name = action(&opening.mix[j].0, j).0;
                    let unit = if opening.mix[j].0.amount > 0. {
                        " big blinds"
                    } else {
                        ""
                    };
                    let mut text = format!("Out of position opening, {move_name}{unit}.");
                    for (name, result) in names.iter().zip(results) {
                        if let Some(open) = result {
                            let qualifier = if open.stop == Stop::Target {
                                ""
                            } else {
                                " provisional"
                            };
                            text.push_str(&format!(
                                " {name} {}{qualifier}.",
                                results::percent(open.mix[j].1)
                            ));
                        } else {
                            text.push_str(&format!(" {name} unavailable."));
                        }
                    }
                    text
                });
                let y = tile.center().y;
                opening_label(ui, pos2(tile.left(), y), &opening.mix[j].0, j, 14.);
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
        "OOP opening  ·  Weighted by legal deals  ·  Sizes in bb  ·  Misses are provisional",
        14.,
        MUTED,
    );
}
