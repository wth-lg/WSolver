use super::*;
use session::retry;

impl Comparison {
    pub fn show(&mut self, ctx: &Context, grade: &Analysis) -> bool {
        let running = self.job.as_ref().is_some_and(|job| !job.cancelled());
        if self.slots.is_empty() {
            return false;
        }
        ctx.input_mut(|i| i.raw.dropped_files.clear());
        let modal = Modal::new(Id::unique("review later play"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(vec2(900., 550.));
                if self.survey.is_some(){
                    return self.show_survey(ui, r, grade);
                }
                if self.checking() {
                    return self.check_status(ui, r, grade);
                }
                if self.choosing {
                    if let Some(index) = self.choose(ui, r, grade) {
                        if self.first == Some(index) { self.first = None; }
                        self.load(ctx, grade, index);
                    }
                    return false;
                }
                let p = r.min;
                let slot = &self.slots[self.active];
                if let Some(first) = self.first && matches!(slot.answer(self.goal), Some(Ok(_))) {
                    self.pair(ui, r, grade, first);
                    return false;
                }
                heading(ui, p + vec2(0., 17.), "Compare later play", 23., TEXT);
                let target = self.goal.percent(grade);
                let context = format!("Compact {}   ·   No rake   ·   Target {target}% of pot", slot.method.title);
                label(ui, p + vec2(229., 18.), &context, 14., MINT);
                readout(ui, rect(p.x, p.y, 585., 36.), "later settings", || format!("Compare later play. {context}"));
                if !running && button(ui, rect(r.right() - 312., p.y, 150., 34.), "Choose method", Some(MINT)) && !repeating(ui) {
                    self.first = None;
                    self.choosing = true;
                    ctx.request_discard("Select a method");
                    return false;
                }
                let back = if running { "Cancel" } else { "Back to grade" };
                if button(ui, rect(r.right() - 152., p.y, 152., 34.), back, None) && !repeating(ui) {
                    return true;
                }
                let d = &grade.decision;
                retry::scene::show(ui, p + vec2(0., 54.), &d.prefix());
                let area = rect(p.x + 370., p.y + 54., 530., 408.);
                match slot.answer(self.goal) {
                    None => {
                        heading(ui, area.min + vec2(0., 95.), "Solving from the start of the street…", 20., TEXT);
                        let note = format!("A fresh solve uses your graded ranges and sizes. Allow up to {} rounds or {} seconds. Escape cancels the comparison.", grade.spot["max_iterations"], grade.spot["max_seconds"]);
                        paragraph(ui, area.shrink2(vec2(0., 121.)), &note, MUTED);
                        readout(ui, area, "later progress", || format!("Solving from the start of the street. {note}"));
                    }
                    Some(Err(reason)) => {
                        heading(ui, area.min + vec2(0., 95.), "Comparison unavailable", 20., GOLD);
                        paragraph(ui, area.with_min_y(area.top() + 124.), explanation(reason), TEXT);
                        readout(ui, area, "later error", || format!("Comparison unavailable. {}", explanation(reason)));
                    }
                    Some(Ok(report)) => report.show(ui, area, d, slot.method.trial),
                }
                ui.painter().hline(r.x_range(), p.y + 480., Stroke::new(1., LINE));
                label(ui, p + vec2(0., 502.), "Your Native grade and session scores stay unchanged.", 15., TEXT);
                if !running && self.first.is_none() && Goal::Original.percent(grade) > TIGHT_TARGET {
                    let other = self.goal.other();
                    let title = if matches!(slot.answer(other), Some(Ok(_))) {
                        format!("Show {}%", other.percent(grade))
                    } else {
                        format!("Check at {}%", other.percent(grade))
                    };
                    if button(ui, rect(r.right()-356., p.y+485., 165., 33.), &title, None) && !repeating(ui) {
                        self.goal = other;
                        self.load(ctx, grade, self.active);
                        return false;
                    }
                }
                if matches!(slot.answer(self.goal), Some(Ok(_)))
                    && button(ui, rect(r.right() - 181., p.y + 485., 181., 33.), "Compare methods", None)
                    && !repeating(ui)
                {
                    self.best_later = false;
                    self.first = Some(self.active);
                    self.choosing = true;
                    ctx.request_discard("Choose second method");
                }
                for (i, (role, key)) in [("OOP", "oop_range"), ("IP", "ip_range")].into_iter().enumerate() {
                    let range = grade.spot[key].as_str().unwrap_or_default();
                    let area = rect(p.x + i as f32 * 455., p.y + 518., 436., 24.);
                    fit(ui, area, &format!("{role}   {range}"), 14., MUTED);
                    readout(ui, area, ("later range", i), || format!("{role} range. {range}"));
                }
                false
            });
        if modal.inner || modal.should_close() {
            if self.survey.is_some() {
                self.exit_survey(ctx);
            } else if self.checking() {
                if let Some(job) = &self.job {
                    job.cancel();
                }
                self.issue = None;
                ctx.request_discard("Keep earlier comparison");
            } else if self.choosing {
                self.first = None;
                self.choosing = false;
                ctx.request_discard("Back to prices");
            } else if let Some(first) = self.first
                && !running
            {
                self.solo(ctx, first);
            } else {
                self.close();
                ctx.request_discard("Return to Native grade");
            }
        }
        true
    }
}

// Compact reports unsupported numeric scales as text, including f32 bounds.
pub(super) fn explanation(reason: &str) -> &str {
    if reason.contains("weight") {
        "Compact cannot represent this mix of range weights reliably. Check for very small weights and grade again if you change the ranges."
    } else if reason.contains("f32") {
        "Compact cannot price this hand reliably at this scale. No comparison is available."
    } else {
        reason
    }
}

pub(super) fn amount(n: f64) -> String {
    if n == 0. {
        "0.000".into()
    } else if n.abs() < 0.001 {
        if n < 0. {
            ">−0.001".into()
        } else {
            "<0.001".into()
        }
    } else {
        format!("{n:.3}")
    }
}

pub(super) fn percent(pct: f64) -> String {
    if pct > 0. && pct < 0.00001 {
        "<0.00001%".into()
    } else {
        format!(
            "{}%",
            format!("{pct:.5}")
                .trim_end_matches('0')
                .trim_end_matches('.')
        )
    }
}

pub(super) fn average(trial: Trial, iterations: u32) -> String {
    let count = trial.averaged_rounds(iterations);
    let rounds = if count == 1 { "round" } else { "rounds" };
    let warmup = trial.first_average() - 1;
    if warmup > 0 {
        format!("{warmup} warmup · {count} {rounds} averaged")
    } else {
        format!("{count} {rounds} averaged")
    }
}

impl Report {
    fn show(&self, ui: &mut Ui, r: Rect, d: &Decision, trial: Trial) {
        let p = r.min;
        let action = |a: &ContinuationAction| {
            retry::action(a.action.kind, a.action.amount, d.observed.to_call_bb)
        };
        let recorded = action(&self.actions[self.recorded]);
        let info = average(trial, self.progress.iterations);
        let title = format!("Recorded   ·   {recorded}");
        fit(ui, rect(p.x, p.y, 278., 29.), &title, 18., TEXT);
        right(
            ui,
            pos2(r.right(), p.y + 14.),
            &info,
            14.,
            if trial == Trial::Wop { GOLD } else { MUTED },
        );
        let rule = "Your opponent uses the same average strategy in both columns. After each move you follow the model’s average play or choose the best responses.";
        readout(ui, r.with_max_y(p.y + 84.), "later rules", || {
            format!("{title}. {info}. {rule}")
        });
        paragraph(ui, rect(p.x, p.y + 37., r.width(), 48.), rule, TEXT);
        let status = match self.stop {
            Stop::Target => "Target met",
            Stop::Iterations => "Provisional · Round limit",
            Stop::Deadline => "Provisional · Time limit",
        };
        let summary = format!(
            "{status}   ·   Round {}   ·   Overall gap {} of pot",
            self.progress.iterations,
            percent(self.progress.exploitability_pct)
        );
        label(
            ui,
            p + vec2(0., 340.),
            &summary,
            14.,
            if self.stop == Stop::Target {
                MUTED
            } else {
                GOLD
            },
        );
        let reach = format!(
            "Your exact cards and this line   ·   {} of legal deals",
            percent(100. * self.joint)
        );
        label(ui, p + vec2(0., 368.), &reach, 15., TEXT);
        readout(
            ui,
            r.with_min_y(p.y + 326.).with_max_y(p.y + 380.),
            "later accuracy",
            || format!("{summary}. {reach}."),
        );
        if self.compatible == 0. {
            let note = "No compatible opponent reaches this decision with your cards. EV and loss are unavailable.";
            let region = r.with_min_y(p.y + 143.).with_max_y(p.y + 290.);
            paragraph(ui, region, note, GOLD);
            readout(ui, region, "missing prices", || note.into());
            return;
        }
        let caveat = if self.own == 0. {
            "Hypothetical only. Your hand has zero measured chance of taking this line."
        } else if self.actions.len() == 1 {
            "This is the only legal move. There is no choice to grade."
        } else {
            "A small overall gap can still hide large errors on rare hands and lines."
        };
        label(ui, p + vec2(0., 395.), caveat, 14., GOLD);
        readout(ui, r.with_min_y(p.y + 382.), "later caveat", || {
            caveat.into()
        });
        for (x, title) in [(244., "Average later play"), (435., "Best later play")] {
            ui.painter().text(
                p + vec2(x, 100.),
                Align2::CENTER_CENTER,
                title,
                bold(16.),
                MINT,
            );
        }
        label(ui, p + vec2(8., 128.), "Move", 14., MUTED);
        for (x, title) in [(236., "EV"), (330., "Loss"), (427., "EV"), (521., "Loss")] {
            right(ui, p + vec2(x, 128.), title, 14., MUTED);
        }
        for (i, a) in self.actions.iter().enumerate() {
            let y = p.y + 158. + i as f32 * 32.;
            let row = rect(p.x, y - 15., r.width(), 30.);
            if i == self.recorded {
                ui.painter().rect_filled(row, 6, rgb(25, 60, 62));
            }
            fit(
                ui,
                rect(p.x + 8., y - 13., 135., 26.),
                &action(a),
                15.,
                TEXT,
            );
            if let Some(v) = a.values {
                readout(ui, row, ("continuation price", i), || {
                    let tag = if i == self.recorded {
                        " Recorded choice."
                    } else {
                        ""
                    };
                    format!(
                        "{}.{tag} Average later play. EV {} bb. Loss {} bb. Best later play. EV {} bb. Loss {} bb.",
                        action(a),
                        amount(f64::from(v.profile)),
                        amount(v.profile_loss),
                        amount(f64::from(v.best_later)),
                        amount(v.best_later_loss)
                    )
                });
                for (x, ev, loss) in [
                    (236., v.profile, v.profile_loss),
                    (427., v.best_later, v.best_later_loss),
                ] {
                    right(ui, pos2(p.x + x, y), amount(f64::from(ev)), 15., TEXT);
                    let (value, color) = if loss == 0. {
                        ("Best".to_owned(), MINT)
                    } else {
                        (amount(loss), GOLD)
                    };
                    right(ui, pos2(p.x + x + 94., y), value, 15., color);
                }
            }
        }
        paragraph(
            ui,
            rect(p.x, p.y + 278., r.width(), 48.),
            "EV is the expected net result in bb from the start of this street. Loss compares each move to the best in its column. Best means zero loss.",
            MUTED,
        );
    }
}
