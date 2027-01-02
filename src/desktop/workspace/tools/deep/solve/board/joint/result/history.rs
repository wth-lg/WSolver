use super::*;
use std::sync::Mutex;
use wsolver::table::turn::Progress;

#[derive(Default)]
pub(in super::super) struct Trace {
    pub(in super::super) done: AtomicU32,
    points: Mutex<Vec<(u32, f64)>>,
}

impl Trace {
    pub(super) fn record(&self, step: Progress, pot: u32) {
        if let Some(gap) = step.gap {
            self.points
                .lock()
                .unwrap()
                .push((step.round, 100. * gap / f64::from(pot)));
        }
        self.done.store(step.round + 1, Ordering::Relaxed);
    }

    pub(in super::super) fn last(&self) -> Option<(u32, f64)> {
        self.points.lock().unwrap().last().copied()
    }

    pub(super) fn finish(&self) -> Chart {
        let data = std::mem::take(&mut *self.points.lock().unwrap());
        Chart {
            index: data.len() - 1,
            data,
            open: false,
        }
    }
}

pub(super) struct Chart {
    index: usize,
    data: Vec<(u32, f64)>,
    pub(super) open: bool,
}

impl Chart {
    pub(super) fn available(&self) -> bool {
        self.data.len() > 1
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect, tuning: Tuning) {
        heading(ui, head.left_center(), "Gap by round", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 175.),
            "Back to accuracy",
            None,
        ) || key(ui, Key::Escape)
        {
            self.open = false;
            ui.ctx().request_discard("Return to the measured gains");
            return;
        }
        panel(ui, area);
        let b = area.shrink(26.);
        let plot = b
            .shrink2(vec2(0., 108.))
            .with_min_x(b.left() + 111.)
            .with_max_x(b.right() - 33.);
        let response = ui.interact(
            plot,
            ui.make_persistent_id("choose checkpoint"),
            Sense::hover(),
        );
        let last = self.data.len() - 1;
        if let Some(p) = response.hover_pos() {
            self.index =
                (((p.x - plot.left()) / plot.width() * last as f32).round() as usize).min(last);
        }
        let prev = rect(b.right() - 245., b.top(), 117., 38.);
        let next = prev.translate(vec2(128., 0.));
        if self.index > 0 && (button(ui, prev, "Earlier", None) || key(ui, Key::ArrowLeft)) {
            self.index -= 1;
            ui.ctx().request_discard("Previous measurement");
        }
        if self.index < last && (button(ui, next, "Later", None) || key(ui, Key::ArrowRight)) {
            self.index += 1;
            ui.ctx().request_discard("Next measurement");
        }
        let (round, gap) = self.data[self.index];
        let title = format!("Round {round}    ·    {gap:.5}% of pot");
        let status = format!(
            "{}    ·    {} of {} rounds completed    ·    Checked every 8 rounds",
            tuning.label(),
            self.data[last].0,
            tuning.rounds
        );
        heading(ui, b.min + vec2(0., 16.), &title, 23., MINT);
        label(ui, b.min + vec2(0., 54.), &status, 15., TEXT);
        let goal = 100. * tuning.target(1).unwrap();
        let peak = self.data.iter().map(|x| x.1).fold(goal, f64::max);
        let y = |v: f64| plot.bottom() - (v / peak) as f32 * plot.height();
        let x = |i: usize| plot.left() + plot.width() * (i as f32 / last as f32);
        let at = |i: usize| pos2(x(i), y(self.data[i].1));
        let p = ui.painter();
        for j in 0..=4 {
            let level = peak * (j as f64) * 0.25;
            p.hline(plot.x_range(), y(level), Stroke::new(1., LINE));
            right(
                ui,
                pos2(plot.left() - 18., y(level)),
                format!("{level:.4}%"),
                14.,
                MUTED,
            );
        }
        p.hline(plot.x_range(), y(goal), Stroke::new(2., GOLD));
        for (i, (r, _)) in self.data.iter().enumerate() {
            if i > 0 {
                p.line_segment([at(i - 1), at(i)], Stroke::new(2.5, MINT));
            }
            if i == 0 || i == last || (i.is_multiple_of(last.div_ceil(8)) && x(last) - x(i) > 46.) {
                p.text(
                    pos2(x(i), plot.bottom() + 24.),
                    Align2::CENTER_CENTER,
                    r.to_string(),
                    bold(14.),
                    TEXT,
                );
            }
            p.circle_filled(
                at(i),
                if self.index == i { 6. } else { 3. },
                if self.index == i { TEXT } else { MINT },
            );
        }
        p.vline(x(self.index), plot.y_range(), Stroke::new(1., MUTED));
        let note = format!("Goal {} of pot", tuning.goal().unwrap());
        let hint = "Point at the line or use the arrow keys to inspect each check. The gap can rise between checks.";
        heading(ui, pos2(b.left(), b.bottom() - 39.), &note, 16., GOLD);
        label(ui, pos2(b.left(), b.bottom() - 9.), hint, 15., MUTED);
        readout(ui, area, "gap checkpoints", || {
            format!("{title}. {status}. {note}. {hint}")
        });
    }
}
