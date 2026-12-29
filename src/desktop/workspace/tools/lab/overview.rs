use super::{results::number, solve::Run, *};
use wsolver::Stop;

impl Lab {
    pub(super) fn method_toggle(&mut self, ui: &mut Ui, r: Rect) -> bool {
        if self.job.is_some() {
            return false;
        }
        let name = if self.all_methods {
            "Two methods"
        } else {
            "All 9 methods"
        };
        if button(
            ui,
            rect(r.left() + 202., r.top() - 3., 130., 31.),
            name,
            Some(BLUE),
        ) {
            self.all_methods = !self.all_methods;
            self.error = None;
            ui.ctx().request_discard("Switch comparison view");
            return true;
        }
        false
    }

    pub(super) fn overview(&self, ui: &mut Ui, r: Rect) {
        let p = r.min;
        heading(ui, p + vec2(0., 12.), "All methods", 21., TEXT);
        if let Some(error) = &self.error {
            paragraph(ui, r.with_min_y(p.y + 50.), error, CORAL);
            return;
        }
        let all = &self.trace.all;
        let done = all.iter().filter(|(_, run)| run.finished.is_some()).count();
        let met = all
            .iter()
            .filter(|(_, run)| matches!(&run.finished, Some((_,Ok(o))) if o.stop == Stop::Target))
            .count();
        let progress = if all.is_empty() {
            "Same game · fresh starts".into()
        } else if done < all.len() {
            format!("{done} of 9 done  ·  {met} met target")
        } else {
            format!("{met} of 9 met target")
        };
        right(ui, r.right_top() + vec2(0., 13.), &progress, 14., MUTED);
        let hint = if all.is_empty() {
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
            let status = match &run.finished {
                Some((_, Ok(o))) => match o.stop {
                    Stop::Iterations => "Round cap",
                    Stop::Deadline => "Time cap",
                    Stop::Target => status,
                },
                Some((_, Err(e))) if e.contains("max_memory_mb") => "Memory cap",
                Some((_, Err(e))) if e.contains("time limit") => "Time cap",
                _ => status,
            };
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
            "Hover over a failed row for details. Check the memory and time limits on the left."
        } else if done == 9 {
            "Choose Two methods to see the first pair’s chart. Times include setup and can vary."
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
