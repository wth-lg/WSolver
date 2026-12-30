use super::*;
use session::retry;

impl Comparison {
    pub fn show(&mut self, ctx: &Context, grade: &Analysis) -> bool {
        let running = self
            .job
            .as_ref()
            .is_some_and(|(c, _)| !c.load(Ordering::Relaxed));
        if self.slots.is_empty() {
            return false;
        }
        ctx.input_mut(|i| i.raw.dropped_files.clear());
        let modal = Modal::new(Id::unique("review later play"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(vec2(900., 550.));
                if self.choosing {
                    if let Some(index) = self.choose(ui, r, grade) {
                        self.load(ctx, grade, index);
                    }
                    return false;
                }
                let p = r.min;
                let slot = &self.slots[self.active];
                heading(ui, p + vec2(0., 17.), "Compare later play", 23., TEXT);
                let target = &grade.spot["target_exploitability"];
                let context = format!("Compact {}   ·   No rake   ·   Target {target}% of pot", slot.method.title);
                label(ui, p + vec2(229., 18.), &context, 14., MINT);
                readout(ui, rect(p.x, p.y, 585., 36.), "later settings", || format!("Compare later play. {context}"));
                if !running && button(ui, rect(r.right() - 312., p.y, 150., 34.), "Choose method", Some(MINT)) && !repeating(ui) {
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
                match &slot.answer {
                    None => {
                        heading(ui, area.min + vec2(0., 95.), "Solving from the start of the street…", 20., TEXT);
                        paragraph(ui, area.shrink2(vec2(0., 121.)), "A fresh solve uses your graded ranges and sizes. Allow up to 2,000 rounds or 15 seconds. Escape cancels the comparison.", MUTED);
                    }
                    Some(Err(reason)) => {
                        heading(ui, area.min + vec2(0., 95.), "Comparison unavailable", 20., GOLD);
                        paragraph(ui, area.with_min_y(area.top() + 124.), explanation(reason), TEXT);
                    }
                    Some(Ok(report)) => report.show(ui, area, d),
                }
                ui.painter().hline(r.x_range(), p.y + 480., Stroke::new(1., LINE));
                label(ui, p + vec2(0., 502.), "This fresh solve compares both styles of later play. Your Native grade and Session scores stay unchanged.", 15., TEXT);
                for (i, (role, key)) in [("OOP", "oop_range"), ("IP", "ip_range")].into_iter().enumerate() {
                    let range = grade.spot[key].as_str().unwrap_or_default();
                    fit(ui, rect(p.x + i as f32 * 455., p.y + 518., 436., 24.), &format!("{role}   {range}"), 14., MUTED);
                }
                false
            });
        if modal.inner || modal.should_close() {
            if self.choosing {
                self.choosing = false;
                ctx.request_discard("Back to prices");
            } else {
                self.close();
                ctx.request_discard("Return to Native grade");
            }
        }
        true
    }
}

// Compact reports unsupported numeric scales as text, including f32 bounds.
fn explanation(reason: &str) -> &str {
    if reason.contains("weight") {
        "Compact cannot represent this mix of range weights reliably. Check for very small weights and grade again if you change the ranges."
    } else if reason.contains("f32") {
        "Compact cannot price this hand reliably at this scale. No comparison is available."
    } else {
        reason
    }
}

fn amount(n: f64) -> String {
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

fn percent(pct: f64) -> String {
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

impl Report {
    fn show(&self, ui: &mut Ui, r: Rect, d: &Decision) {
        let p = r.min;
        let action = |a: &ContinuationAction| {
            retry::action(a.action.kind, a.action.amount, d.observed.to_call_bb)
        };
        let recorded = action(&self.actions[self.recorded]);
        heading(
            ui,
            p + vec2(0., 14.),
            format!("Recorded   ·   {recorded}"),
            20.,
            TEXT,
        );
        paragraph(
            ui,
            rect(p.x, p.y + 37., r.width(), 48.),
            "Your opponent uses the same average strategy in both columns. After each move you follow the model’s average play or choose the best responses.",
            TEXT,
        );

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
            summary,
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
        label(ui, p + vec2(0., 368.), reach, 15., TEXT);
        if self.compatible == 0. {
            paragraph(
                ui,
                r.with_min_y(p.y + 143.),
                "No compatible opponent reaches this decision with your cards. EV and loss are unavailable.",
                GOLD,
            );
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
