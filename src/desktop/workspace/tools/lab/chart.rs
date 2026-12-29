//! Inspect retained trainer measurements. Track the selected round because a
//! live trace can drop intermediate checks as it grows.
mod plot;

use super::*;
use results::{goal, number};
use wsolver::postflop::Progress;

const COLORS: [Color32; 2] = [MINT, BLUE];

pub(super) struct Inspector {
    run: usize,
    round: Option<u32>,
    elapsed: bool,
}

fn key(ui: &Ui, k: Key) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
}

impl Lab {
    pub(super) fn preview(&mut self, ui: &Ui, r: Rect) {
        let pair = self.view == View::Methods;
        let top = r.min - vec2(0., if pair { 34. } else { 39. });
        let expand = button(
            ui,
            Rect::from_min_size(top, vec2(108., 28.)),
            "Inspect chart",
            None,
        );
        let badge = Rect::from_min_size(top + vec2(114., 4.), Vec2::splat(20.));
        outline(ui, badge, 4, LINE);
        ui.painter()
            .text(badge.center(), Align2::CENTER_CENTER, "I", bold(13.), MUTED);
        let shortcut = self.inspector.is_none()
            && !self.details
            && !ui.ctx().text_edit_focused()
            && !Popup::is_any_open(ui.ctx())
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && key(ui, Key::I);
        let pick = plot::draw(ui, r, self, None);
        if !pair {
            label(ui, r.left_bottom() + vec2(9., -13.), "Round", 12., MUTED);
            label(ui, top + vec2(143., 14.), "Log axes", 12., MUTED);
        }
        let (run, round) = if let Some(pick) = pick.filter(|p| p.clicked) {
            (pick.run, Some(pick.check.iterations))
        } else if expand || shortcut {
            (usize::from(self.trace.runs[0].points.is_empty()), None)
        } else {
            return;
        };
        self.inspector = Some(Inspector {
            run,
            round,
            elapsed: false,
        });
    }
}

impl Inspector {
    pub(super) fn show(&mut self, ctx: &Context, lab: &Lab) -> bool {
        let modal = Modal::new(Id::unique("lab chart"))
            .frame(Frame::new().fill(PANEL).inner_margin(22).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(215))
            .show(ctx, |ui| {
                let size = (ctx.content_rect().size() - Vec2::splat(80.)).min(vec2(1120., 735.));
                let (_, r) = ui.allocate_space(size);
                self.content(ui, r, lab)
            });
        modal.inner && !modal.should_close()
    }

    fn content(&mut self, ui: &Ui, r: Rect, lab: &Lab) -> bool {
        let h = |x, w| rect(r.right() - x, r.top(), w, 35.);
        heading(ui, r.min + vec2(0., 15.), "Gap checkpoints", 24., TEXT);
        if button(ui, h(465., 100.), "Rounds", (!self.elapsed).then_some(BLUE)) {
            self.elapsed = false;
        }
        if button(
            ui,
            h(357., 126.),
            "Elapsed time",
            self.elapsed.then_some(BLUE),
        ) {
            self.elapsed = true;
        }
        if key(ui, Key::T) {
            self.elapsed = !self.elapsed;
        }
        if let Some(job) = &lab.job
            && button(ui, h(213., 116.), "Cancel run", Some(CORAL))
        {
            job.stop();
            return false;
        }
        if button(ui, h(86., 86.), "Close", None) {
            return false;
        }

        let pair = lab.view == View::Methods;
        let count = if pair { 2 } else { 1 };
        let width = (r.width() + 12.) / count as f32;
        for i in 0..count {
            let card = rect(r.left() + width * i as f32, r.top() + 72., width - 12., 72.);
            self.method(ui, card, lab, i);
        }
        let axis = if self.elapsed {
            "Elapsed from setup (ms)"
        } else {
            "Round"
        };
        label(
            ui,
            r.min + vec2(0., 170.),
            format!("Gap (% of pot)   ·   {axis}   ·   Log axes   ·   Rings mark the latest check"),
            15.,
            TEXT,
        );
        right(
            ui,
            r.right_top() + vec2(0., 170.),
            format!("Target   {}% pot", goal(lab.trace.target)),
            15.,
            GOLD,
        );
        readout(
            ui,
            rect(r.left(), r.top() + 151., r.width(), 36.),
            "gap chart",
            || {
                format!(
                    "Gap checkpoints. {}. Gap as a percentage of the starting pot, by {axis}. Log scales. Target {}% of pot. The gap is the average gain if each player improves alone.",
                    lab.draft.source,
                    goal(lab.trace.target)
                )
            },
        );
        let row = r.bottom() - 135.;
        let graph = r.with_min_y(r.top() + 191.).with_max_y(row - 35.);
        let hint = r.min + vec2(0., 46.);
        if let Some(pick) = plot::draw(ui, graph, lab, Some(self)) {
            let p = pick.check;
            let name = trial_name(lab.trials()[pick.run]);
            let message = format!(
                "Under pointer   ·   {name}   ·   Round {}   ·   {} ms   ·   Gap {}% pot   ·   Click to select",
                p.iterations,
                number(p.seconds * 1000., 5),
                number(p.exploitability_pct, 7)
            );
            label(ui, hint, message, 14., COLORS[pick.run]);
            if pick.clicked {
                self.run = pick.run;
                self.round = Some(p.iterations);
            }
        } else {
            let source = lab.draft.source;
            label(
                ui,
                hint,
                format!(
                    "{source}   ·   Gap is the average gain if each player improves alone. A check at or below target ends the run."
                ),
                14.,
                MUTED,
            );
        }
        self.readout(ui, r.with_min_y(row), lab);
        let timing = if lab.comparison.long() {
            "Wall time includes the first 500 rounds. WOP-CFR starts averaging on round 501. Only completed checks appear here."
        } else if pair {
            "Each method has its own clock. Check time includes setup. Wall time continues through solver return."
        } else {
            "Time at a checkpoint includes setup and stops at measurement. The complete run can take longer."
        };
        label(ui, r.left_bottom() - vec2(0., 35.), timing, 14., MUTED);
        readout(
            ui,
            r.with_min_y(r.bottom() - 48.),
            "checkpoint shortcuts",
            || {
                let switch = if pair {
                    "1 or 2 selects a method. "
                } else {
                    ""
                };
                format!(
                    "{timing} {switch}Left and right step through checks. Home selects the first. End follows the latest. T switches axes. Escape closes."
                )
            },
        );
        let keys = if pair {
            "1 / 2 choose method   ·   "
        } else {
            ""
        };
        label(
            ui,
            r.left_bottom() - vec2(0., 10.),
            format!(
                "Click a point   ·   {keys}Left / Right step   ·   Home / End jump   ·   T changes axis   ·   Esc closes"
            ),
            14.,
            TEXT,
        );
        true
    }

    fn method(&mut self, ui: &Ui, card: Rect, lab: &Lab, i: usize) {
        let run = &lab.trace.runs[i];
        let name = trial_name(lab.trials()[i]);
        let color = COLORS[i];
        ui.painter().rect_filled(card, 9, WELL);
        if !run.points.is_empty() {
            let click = hit(ui, card, ("trace", i));
            click.widget_info(|| WidgetInfo::selected(Role::Tab, true, self.run == i, name));
            if click.clicked() || key(ui, [Key::Num1, Key::Num2][i]) {
                self.run = i;
                self.round = None;
            }
            if click.hovered() || click.has_focus() || i == self.run {
                outline(ui, card, 9, if self.run == i { color } else { MUTED });
            }
        }
        let at = card.min + vec2(16., 21.);
        let sampled = if run.checks > run.points.len() {
            "   ·   Sampled"
        } else {
            ""
        };
        heading(
            ui,
            at,
            format!("{}   ·   {name}{sampled}", i + 1),
            17.,
            color,
        );
        let (status, tint) = if lab.view == View::Single {
            lab.single_status()
        } else {
            methods::status(run)
        };
        right(ui, card.right_top() + vec2(-16., 21.), status, 14., tint);
        let summary = if let Some(last) = run.points.last() {
            let mut s = format!(
                "Latest round {}   ·   Gap {}%",
                last.iterations,
                number(last.exploitability_pct, 6)
            );
            if let Some((wall, _)) = &run.finished {
                s.push_str(&format!(
                    "   ·   Wall {} ms",
                    number(wall.as_secs_f64() * 1000., 3)
                ));
            }
            s
        } else {
            "No measured checkpoints".into()
        };
        readout(
            ui,
            card.with_min_y(at.y + 11.),
            ("checkpoint run", i),
            || format!("Method {}. {name}. {status}. {summary}.", i + 1),
        );
        label(ui, at + vec2(0., 29.), summary, 14., MUTED);
    }

    fn readout(&mut self, ui: &Ui, r: Rect, lab: &Lab) {
        let run = &lab.trace.runs[self.run];
        let points = &run.points;
        let last = points.len() - 1;
        // If a sample was thinned, advance to the next retained round.
        let mut index = self.round.map_or(last, |n| {
            points.partition_point(|p| p.iterations < n).min(last)
        });
        let steps = [
            ("First", Key::Home),
            ("Previous", Key::ArrowLeft),
            ("Next", Key::ArrowRight),
            ("Latest", Key::End),
        ];
        for (i, (name, k)) in steps.into_iter().enumerate() {
            let slot = rect(r.right() - 388. + 98. * i as f32, r.top() - 17., 94., 34.);
            if button(ui, slot, name, None) || key(ui, k) {
                index = match k {
                    Key::Home => 0,
                    Key::ArrowLeft => index.saturating_sub(1),
                    Key::ArrowRight => (index + 1).min(last),
                    _ => last,
                };
                self.round = (k != Key::End).then_some(points[index].iterations);
            }
        }
        let check = points[index];
        if self.round.is_some() {
            self.round = Some(check.iterations);
        }
        let name = trial_name(lab.trials()[self.run]);
        let mut where_at = format!("{name}   ·   Check {} of {}", index + 1, points.len());
        if run.checks > points.len() {
            where_at.push_str(&format!(" kept   ·   Sampled from {}", run.checks));
        }
        heading(ui, r.min, where_at, 17., COLORS[self.run]);
        let trial = lab.trials()[self.run];
        let rounds = if trial == Trial::Wop {
            (
                "Round / averaged",
                format!(
                    "{} / {}",
                    check.iterations,
                    trial.averaged_rounds(check.iterations)
                ),
            )
        } else {
            ("Round", check.iterations.to_string())
        };
        let (state, ink) = if check.exploitability_pct <= f64::from(lab.trace.target) {
            ("Within target", MINT)
        } else {
            ("Above target", GOLD)
        };
        let gap_label = format!("Gap · {state}");
        let time = number(check.seconds * 1000., 5);
        let gap = format!("{}%", number(check.exploitability_pct, 7));
        let [oop, ip] = check.ev.map(|ev| number(ev, 5));
        let values = [
            (rounds.0, &rounds.1, TEXT),
            ("At check (ms)", &time, TEXT),
            (gap_label.as_str(), &gap, ink),
            ("OOP EV (bb)", &oop, TEXT),
            ("IP EV (bb)", &ip, TEXT),
        ];
        readout(
            ui,
            r.with_min_y(r.top() + 22.).with_max_y(r.top() + 85.),
            "selected checkpoint",
            || {
                let kept = if run.checks > points.len() {
                    format!(" Sampled from {} checks.", run.checks)
                } else {
                    String::new()
                };
                format!(
                    "Selected {name} check {} of {}.{kept} Round {}. {} averaged. {time} milliseconds from setup. Gap {gap} of pot. {state}. Out of position expected value {oop} big blinds. In position expected value {ip} big blinds.",
                    index + 1,
                    points.len(),
                    check.iterations,
                    trial.averaged_rounds(check.iterations)
                )
            },
        );
        for (j, (title, value, color)) in values.into_iter().enumerate() {
            let x = r.left() + j as f32 * r.width() / 5.;
            label(ui, pos2(x, r.top() + 39.), title, 14., MUTED);
            heading(ui, pos2(x, r.top() + 65.), value, 19., color);
        }
    }
}
