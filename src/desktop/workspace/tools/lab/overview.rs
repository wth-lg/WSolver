use super::{results::number, solve::Run, *};
use wsolver::Stop;

pub(super) fn outcome(finished: &Result<solve::Opening, String>) -> (&'static str, &'static str) {
    match finished {
        Ok(ok) => match ok.stop {
            Stop::Target => ("Target met", "target"),
            Stop::Iterations => ("Round cap", "round_limit"),
            Stop::Deadline => ("Time cap", "time_limit"),
        },
        Err(e) if e.contains("max_memory_mb") => ("Memory cap", "memory_limit"),
        Err(e) if e.contains("time limit") => ("Time cap", "time_limit"),
        Err(_) => ("Failed", "failed"),
    }
}

impl Lab {
    pub(super) fn load_pair(&mut self) {
        self.first_row = None;
        if !self.trace.all.is_empty() {
            self.trace.runs = self.methods.0.map(|m| {
                self.trace
                    .all
                    .iter()
                    .find(|(saved, _)| *saved == m)
                    .expect("the comparison contains every method")
                    .1
                    .clone()
            });
        }
        self.changes = hands::Pair::new(&self.trace.runs);
    }

    fn pick_row(&mut self, ui: &Ui, i: usize) {
        match self.first_row.take() {
            None => self.first_row = Some(i),
            Some(first) if first != i => {
                self.methods.0 = [first, i].map(|index| self.trace.all[index].0);
                self.load_pair();
                self.comparison = Comparison::Pair;
            }
            _ => {}
        }
        ui.ctx().request_discard("Pick a comparison row");
    }

    pub(super) fn method_toggle(&mut self, ui: &mut Ui, r: Rect) -> bool {
        if self.job.is_some() {
            return false;
        }
        let long = self.comparison.long();
        let pair = self.comparison == Comparison::Pair;
        if button(
            ui,
            rect(r.left() + 202., r.top() - 3., 130., 31.),
            if pair { "All 9 methods" } else { "Two methods" },
            Some(BLUE),
        ) {
            if long {
                self.clear_result();
            }
            self.first_row = None;
            self.comparison = if pair {
                Comparison::All
            } else {
                Comparison::Pair
            };
            self.error = None;
            ui.ctx().request_discard("Switch comparison view");
            return true;
        }
        if (pair || long || self.trace.all.is_empty())
            && button(
                ui,
                rect(r.left() + 342., r.top() - 3., 112., 31.),
                if long { "Paired river" } else { "Long trial" },
                Some(GOLD),
            )
        {
            self.reset();
            if long {
                self.draft = Draft::paired();
            } else {
                self.comparison = Comparison::Long { wop_first: false };
            }
            ui.ctx().request_discard("Set up a delayed comparison");
            return true;
        }
        false
    }

    pub(super) fn overview(&mut self, ui: &mut Ui, r: Rect) {
        let p = r.min;
        heading(ui, p + vec2(0., 12.), "All methods", 21., TEXT);
        if let Some(error) = &self.error {
            paragraph(ui, r.with_min_y(p.y + 50.), error, CORAL);
            return;
        }
        let ready = self.job.is_none() && self.trace.all.len() == 9;
        if ready {
            self.copy_table(ui, rect(r.left() + 342., r.top() - 3., 112., 31.));
        }
        let all = &self.trace.all;
        let done = all.iter().filter(|(_, run)| run.finished.is_some()).count();
        let met = all
            .iter()
            .filter(|(_, run)| matches!(&run.finished, Some((_,Ok(o))) if o.stop == Stop::Target))
            .count();
        let progress = if all.is_empty() {
            if r.width() < 655. {
                "Fresh starts".into()
            } else {
                "Same game · fresh starts".into()
            }
        } else if done < all.len() {
            format!("{done} of 9 done  ·  {met} met target")
        } else {
            format!("{met} of 9 met target")
        };
        right(ui, r.right_top() + vec2(0., 13.), &progress, 14., MUTED);
        if ready
            && !self.details
            && !ui.ctx().text_edit_focused()
            && !Popup::is_any_open(ui.ctx())
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::I))
        {
            let row = method_name(all[self.first_row.unwrap_or(0)].0);
            let id = ui.make_persistent_id(("method row", row));
            ui.memory_mut(|m| m.request_focus(id));
        }
        let pair_hint;
        let hint = if let Some(i) = self.first_row {
            let first = method_name(all[i].0);
            pair_hint = format!(
                "{first} selected. Choose another row to compare, or select {first} again to clear."
            );
            &pair_hint
        } else if ready {
            "Choose two rows to inspect their results. The chart uses the runs you see here."
        } else if all.is_empty() {
            "Choose the first two on the left. Run all 9 starts each method separately."
        } else {
            "Check the target first. Lower gaps leave less room to improve."
        };
        label(ui, p + vec2(0., 48.), hint, 15., TEXT);
        readout(ui, r.with_max_y(p.y + 61.), "method totals", || {
            format!("{progress}. {hint}")
        });
        let stride = ((r.height() - 155.) / 9.).min(58.);
        draw(
            ui,
            r,
            p.y + 82.,
            [
                "Method",
                "Result",
                "Rounds",
                "Gap (% pot)",
                "Wall time",
                "Est. MiB",
            ],
            MUTED,
            true,
        );
        let waiting = Run::default();
        let mut pick = None;
        for (i, m) in self.methods.lineup().into_iter().enumerate() {
            let (name, run) = match all.get(i) {
                Some((m, run)) => (method_name(*m), run),
                None => (method_name(m), &waiting),
            };
            let tile = rect(p.x, p.y + 98. + i as f32 * stride, r.width(), stride - 3.);
            if i % 2 == 0 {
                ui.painter().rect_filled(tile, 6, WELL);
            }
            let (status, color) = methods::status(run);
            if ready {
                let selected = self.first_row == Some(i);
                let hit =
                    hit(ui, tile, ("method row", name)).on_hover_cursor(CursorIcon::PointingHand);
                hit.widget_info(|| {
                    WidgetInfo::selected(
                        Role::Button,
                        hit.enabled(),
                        selected,
                        format!("Pick {name}"),
                    )
                });
                if selected || hit.hovered() || hit.has_focus() {
                    ui.painter().rect_filled(
                        tile,
                        6,
                        WELL.lerp_to_gamma(
                            if selected { MINT } else { BLUE },
                            if selected { 0.22 } else { 0.11 },
                        ),
                    );
                }
                if selected || hit.has_focus() {
                    outline(ui, tile, 6, if hit.has_focus() { TEXT } else { MINT });
                }
                if hit.clicked() {
                    pick = Some(i);
                }
            }
            let status = run
                .finished
                .as_ref()
                .map_or(status, |(_, done)| outcome(done).0);
            let (rounds, gap) = run.points.last().map_or_else(
                || ("—".into(), "—".into()),
                |v| (v.iterations.to_string(), number(v.exploitability_pct, 6)),
            );
            let time = run
                .started
                .map_or_else(|| "—".into(), |start| methods::elapsed(run, start));
            let mem = run.memory.map_or_else(
                || "—".into(),
                |m| {
                    let mb = m.estimate as f64 / 1048576.;
                    if mb < 0.01 {
                        "<0.01".into()
                    } else {
                        format!("{mb:.2}")
                    }
                },
            );
            draw(
                ui,
                r,
                tile.center().y,
                [name, status, &rounds, &gap, &time, &mem],
                color,
                false,
            );
            let why = if let Some((_, Err(e))) = &run.finished {
                ui.interact(
                    tile,
                    ui.make_persistent_id(("failed method", i)),
                    Sense::hover(),
                )
                .on_hover_text(e.replace(
                    "max_memory_mb",
                    "the memory limit. Try smaller ranges or raise Limit (MiB).",
                ));
                e.as_str()
            } else {
                ""
            };
            readout(ui, tile, ("comparison", i), || {
                format!(
                    "{name} · {status} · {rounds} rounds · gap {gap}% pot · wall {time} · estimated {mem} MiB {why}"
                )
            });
        }
        if let Some(i) = pick {
            self.pick_row(ui, i);
            return;
        }
        let foot = p.y + 98. + 9. * stride;
        label(
            ui,
            pos2(p.x, foot + 15.),
            "Round and time caps mean a miss. Compare times only for runs that met the target.",
            14.,
            TEXT,
        );
        let hint = if all
            .iter()
            .any(|(_, r)| matches!(r.finished, Some((_, Err(_)))))
        {
            "Hover for details or press I, use the arrow keys and pick two rows with Enter."
        } else if done == 9 {
            "Press I to focus   ·   Arrow keys to move   ·   Enter to pick   ·   Times include setup"
        } else {
            "Wall time includes setup. Memory is an estimate for one run at a time."
        };
        label(ui, pos2(p.x, foot + 39.), hint, 14., MUTED);
    }
}

fn draw(ui: &Ui, r: Rect, y: f32, cells: [&str; 6], color: Color32, header: bool) {
    let at = |fraction| pos2(r.left() + 8. + (r.width() - 16.) * fraction, y);
    let text = if header { MUTED } else { TEXT };
    label(ui, at(0.), cells[0], 14., text);
    label(ui, at(0.175), cells[1], 14., color);
    for (&value, x) in cells[2..].iter().zip([0.45, 0.65, 0.84, 1.]) {
        right(ui, at(x), value, 14., text);
    }
}
