//! Keep the other completed result only for this action and percentage.
//! A switch reuses its reports. There are no live trainer arrays to resume.
use super::*;

fn name(update: Update) -> &'static str {
    match update {
        Update::Regret => "Standard",
        Update::Mirror => "Mirror",
    }
}

fn score(phase: &Phase) -> Option<(Update, u32)> {
    let Phase::Ready(c) = phase else {
        return None;
    };
    let rate = c.solved.opening_rate()?;
    Some((rate.update, c.solved.solution().iterations))
}

fn switch(to: Update) -> &'static str {
    match to {
        Update::Regret => "Show Standard",
        Update::Mirror => "Show Mirror",
    }
}

impl Input {
    pub(in crate::desktop::study::lock) fn switch_focus(&self) -> Option<&'static str> {
        Some(switch(score(self.other.as_ref()?)?.0))
    }
}

impl Editor {
    pub(in crate::desktop::study::lock) fn alternate(
        &mut self,
        ui: &mut Ui,
        right_area: Rect,
        study: &Study,
    ) -> Option<Task> {
        let s = self.scale();
        let (method, rounds) = score(&self.phase)?;
        let r = rect(
            right_area.left(),
            right_area.bottom() - 40.,
            right_area.width(),
            40.,
        );
        let key = r.with_max_x(r.left() + 164.);
        let caption = r.with_min_x(key.right() + 12.);
        if let Some(other) = &mut self.rate.other {
            let (next, count) = score(other)?;
            let open = caption.with_min_x(caption.right() - 144.);
            let caption = caption.with_max_x(open.left() - 10.);
            if control(ui, open, OPEN_RUNS, None, s) {
                self.rate.comparing = true;
                self.initial_focus = Some(runs::BACK);
                ui.ctx().request_discard("See both measurements");
                return None;
            }
            let label = switch(next);
            let unit = |n| if n == 1 { "round" } else { "rounds" };
            let text = format!(
                "{}   {} {}     ·     {}   {} {}",
                name(method),
                rounds,
                unit(rounds),
                name(next),
                count,
                unit(count)
            );
            let brief = format!("{} {rounds}   ·   {} {count}", name(method), name(next));
            ui.painter().text(
                caption.center(),
                Align2::CENTER_CENTER,
                &brief,
                fit(ui, &brief, 14. * s, caption.width()),
                TEXT,
            );
            readout(ui, caption, "both methods", || text.clone());
            if control(ui, key, label, None, s) {
                if let Phase::Ready(c) = &mut self.phase {
                    c.replies = None;
                }
                std::mem::swap(&mut self.phase, other);
                self.rate.update = next;
                self.view.at_opening();
                self.initial_focus = Some(switch(method));
                ui.ctx()
                    .request_discard("Switch to the other measured rate");
            }
            return None;
        }

        let (next, label) = match method {
            Update::Regret => (Update::Mirror, "Solve Mirror"),
            Update::Mirror => (Update::Regret, "Solve Standard"),
        };
        let text = if next == Update::Mirror {
            "Try an experimental update and keep both results."
        } else {
            "Solve the same rate and keep both results."
        };
        ui.painter().text(
            caption.left_center(),
            Align2::LEFT_CENTER,
            text,
            fit(ui, text, 14. * s, caption.width()),
            MUTED,
        );
        readout(ui, caption, "other opening update", || text.into());
        if !control(ui, key, label, None, s) {
            return None;
        }

        let Phase::Ready(c) = &mut self.phase else {
            return None;
        };
        let rule = c.solved.opening_rate()?;
        c.replies = None;
        let key = study.solved.tree().decisions()[0].choices[rule.column]
            .key
            .clone();
        self.rate.other = Some(std::mem::replace(&mut self.phase, Phase::Draft));
        self.rate.update = next;
        ui.ctx()
            .request_discard("Run the alternative opening update");
        Some(Task::Rate {
            key,
            target: rule.target,
            update: next,
        })
    }

    pub(super) fn restore(&mut self, ui: &mut Ui, r: Rect, s: f32) {
        let Some((update, _)) = self.rate.other.as_ref().and_then(score) else {
            return;
        };
        let label = match update {
            Update::Regret => "Restore Standard",
            Update::Mirror => "Restore Mirror",
        };
        if control(ui, r, label, None, s) {
            self.phase = self.rate.other.take().unwrap();
            self.rate.update = update;
            self.view.at_opening();
            self.initial_focus = Some(OPEN);
            ui.ctx().request_discard("Restore the first method");
        }
    }
}
