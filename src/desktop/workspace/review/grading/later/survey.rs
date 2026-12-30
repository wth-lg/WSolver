//! Compare actions across methods on a single recorded decision.
mod actions;
use super::*;
use session::retry;
use view::{amount, average, percent};

#[derive(Clone, Copy)]
pub(super) struct Survey {
    from: usize,
    original: Goal,
    action: Option<usize>,
}

impl Comparison {
    pub(super) fn open_survey(&mut self, ctx: &Context) {
        self.survey = Some(Survey {
            from: self.active,
            original: self.goal,
            action: None,
        });
        self.choosing = false;
        self.best_later = false;
        ctx.request_discard("See all methods");
    }

    pub(super) fn exit_survey(&mut self, ctx: &Context) {
        if let Some(job) = &self.job {
            job.cancel();
        } else if let Some(survey) = self.survey.take() {
            self.active = survey.from;
            self.goal = survey.original;
        }
        ctx.request_discard("Stop or leave survey");
    }

    pub(super) fn show_survey(&mut self, ui: &mut Ui, r: Rect, grade: &Analysis) -> bool {
        let priced = |s: &Slot| matches!(s.answer(self.goal), Some(Ok(_)));
        let missing = self.slots.iter().filter(|s| !priced(s)).count();
        let p = r.min;
        let at = |x, y| p + vec2(x, y);
        let action = actions::controls(
            ui,
            p,
            grade,
            self.goal,
            self.survey.as_mut().unwrap(),
            &mut self.best_later,
        );
        let run = if missing == self.slots.len() {
            format!("Run all {missing}")
        } else {
            format!("Run {missing} more")
        };
        if !self.busy()
            && missing > 0
            && button(ui, rect(p.x + 571., p.y, 161., 34.), &run, Some(MINT))
            && !repeating(ui)
        {
            self.run_table(ui.ctx(), grade, self.goal);
            return false;
        }
        let exit = if self.busy() {
            "Stop run"
        } else {
            "Back to prices"
        };
        if button(ui, rect(p.x + 744., p.y, 156., 34.), exit, None) && !repeating(ui) {
            return true;
        }

        label(ui, at(12., 94.), "Method", 14., MUTED);
        label(ui, at(136., 94.), "Result", 14., MUTED);
        for (x, title) in [
            (406., "Overall gap"),
            (540., "Averaged"),
            (650., "Frequency"),
            (764., "EV (bb)"),
            (886., "Loss (bb)"),
        ] {
            right(ui, at(x, 94.), title, 14., MUTED);
        }
        let mut met = 0;
        let mut hypothetical = false;
        for (i, slot) in self.slots.iter().enumerate() {
            let row = rect(p.x, p.y + 111. + i as f32 * 35., r.width(), 32.);
            let active = self.busy() && i == self.active;
            let answer = slot.answer(self.goal);
            if matches!(answer, Some(Ok(report)) if report.stop == Stop::Target) {
                met += 1;
            }
            hypothetical |= matches!(answer, Some(Ok(report)) if report.joint==0.);
            show_row(
                ui,
                row,
                slot.method,
                answer,
                active,
                action,
                self.best_later,
            );
        }
        let count = self.slots.len();
        let stats = format!(
            "{} of {count} solved   ·   {met} met the target",
            count - missing
        );
        let tip = match &self.job {
            Some(job) if job.cancelled() => "Stopping… Your completed results will stay here.".to_string(),
            Some(_) => format!("Running {}. Stop at any time to keep completed results.", self.slots[self.active].method.title),
            None if missing>0 => format!("Run one method at a time. Allow up to {} rounds or {} seconds per method.", grade.spot["max_iterations"],grade.spot["max_seconds"]),
            None if self.best_later => "Best later play. You choose the best replies against each fixed average opponent. Frequencies stay the same.".to_string(),
            None => "The gap covers the whole game. Both players follow their average play after this move. No rake.".to_string(),
        };
        if !self.busy() && Goal::Original.percent(grade) > TIGHT_TARGET {
            let next = self.goal.other();
            let cached = self
                .slots
                .iter()
                .all(|slot| matches!(slot.answer(next), Some(Ok(_))));
            if actions::change_goal(
                ui,
                rect(p.x + 687., p.y + 469., 213., 34.),
                next.percent(grade),
                cached,
            ) {
                self.run_table(ui.ctx(), grade, next);
                return false;
            }
        }
        if hypothetical {
            let note = "* Your hand never reaches this line here.";
            label(ui, at(337., 486.), note, 14., GOLD);
            readout(
                ui,
                rect(p.x + 337., p.y + 469., 341., 32.),
                "missing reach",
                || note.into(),
            );
        } else if missing == 0 {
            let note = "WOP-CFR starts averaging after 500 rounds.";
            label(ui, at(337., 486.), note, 14., MUTED);
            readout(
                ui,
                rect(p.x + 337., p.y + 469., 341., 32.),
                "survey warmup",
                || note.into(),
            );
        }
        label(ui, at(0., 486.), &stats, 16., MINT);
        label(ui, at(0., 522.), &tip, 15., TEXT);
        readout(ui, r.with_min_y(p.y + 504.), "survey progress", || {
            format!("{stats}. {tip}")
        });
        false
    }

    fn run_table(&mut self, ctx: &Context, grade: &Analysis, goal: Goal) {
        self.goal = goal;
        let indices: Vec<_> = (0..self.slots.len()).collect();
        self.solve(ctx, grade, goal, &indices);
    }
}

fn show_row(
    ui: &mut Ui,
    r: Rect,
    method: Choice,
    answer: Option<&Answer>,
    active: bool,
    action: (Kind, f32),
    best: bool,
) {
    let p = r.left_center();
    let at = |x| p + vec2(x, 0.);
    let title = method.title;
    ui.painter()
        .rect_filled(r, 6, if active { rgb(25, 62, 62) } else { WELL });
    heading(ui, at(12.), title, 15., TEXT);
    let report = match answer {
        Some(Ok(report)) => report,
        other => {
            let (state, color) = match other {
                Some(Err(error)) => (error.as_str(), GOLD),
                _ if active => ("Solving…", MINT),
                _ => ("Ready to run", MUTED),
            };
            fit(ui, r.with_min_x(r.left() + 136.), state, 14., color);
            readout(ui, r, ("survey row", method.key), || {
                format!("{title}. {state}")
            });
            return;
        }
    };
    let (stop, color) = match report.stop {
        Stop::Target => ("Target met", MINT),
        Stop::Iterations => ("Provisional · Rounds", GOLD),
        Stop::Deadline => ("Provisional · Time", GOLD),
    };
    if report.joint == 0. {
        label(ui, at(115.), "*", 17., GOLD);
    }
    label(ui, at(136.), stop, 14., color);
    let gap = percent(report.progress.exploitability_pct);
    let rounds = report.progress.iterations;
    let count = method.trial.averaged_rounds(rounds);
    let Some(a) = report
        .actions
        .iter()
        .find(|a| (a.action.kind, a.action.amount) == action)
    else {
        let error = "Wager unavailable";
        label(ui, at(659.), error, 14., GOLD);
        readout(ui, r, ("survey row", method.key), || {
            format!("{title}. {error}")
        });
        return;
    };
    let freq = pair::frequency(a.frequency);
    let (ev, loss) = a.values.map_or(("—".into(), "—".into()), |v| {
        if best {
            (amount(f64::from(v.best_later)), amount(v.best_later_loss))
        } else {
            (amount(f64::from(v.profile)), amount(v.profile_loss))
        }
    });
    for (x, value) in [
        (406., &gap),
        (540., &count.to_string()),
        (650., &freq),
        (764., &ev),
        (886., &loss),
    ] {
        right(ui, at(x), value, 15., TEXT);
    }
    readout(ui, r, ("survey row", method.key), || {
        let window = average(method.trial, rounds);
        let prices = if a.values.is_some() {
            format!("EV {ev} bb. Loss {loss} bb.")
        } else {
            "EV and loss unavailable.".into()
        };
        let reach = if report.joint == 0. {
            " Hypothetical. This hand never reaches this choice."
        } else {
            ""
        };
        format!("{title}. {stop}. Gap {gap} of pot. {window}. Frequency {freq}. {prices}{reach}")
    });
}
