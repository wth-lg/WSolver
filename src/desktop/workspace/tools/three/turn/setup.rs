use super::{Draft, Run, Turn, focus, repeating, view::note};
use crate::desktop::paint::*;
use chop_solver::cards::parse_board;
use eframe::egui::*;
use std::sync::atomic::Ordering;

impl Turn {
    pub(super) fn edit(
        &mut self,
        ui: &mut Ui,
        form: Rect,
        desk: Rect,
        escape: bool,
        first: bool,
    ) -> bool {
        panel(ui, form);
        let r = form.shrink(14.);
        let previous = self.previous.is_some();
        if first {
            focus(
                ui,
                if previous {
                    "Back to result"
                } else {
                    "Back to solver"
                },
            );
        }
        if button(
            ui,
            rect(r.left(), r.top(), 125., 29.),
            "Back to solver",
            None,
        ) && !repeating(ui)
        {
            return true;
        }
        if escape
            || previous
                && button(
                    ui,
                    rect(r.left() + 131., r.top(), 126., 29.),
                    "Back to result",
                    None,
                )
                && !repeating(ui)
        {
            let Some((draft, settings, run)) = self.previous.take() else {
                return true;
            };
            self.preview = Default::default();
            self.draft = draft;
            self.settings = settings;
            self.run = Some(run);
            self.error = None;
            self.stage = None;
            ui.ctx().request_discard("Return to measured turn");
            return false;
        }
        match self.draft.edit(ui, r, true) {
            Ok(false) => {}
            change => {
                self.error = change.err();
                self.preview.clear();
            }
        }
        let y = r.bottom() - 168.;
        let controls = |i: usize, n: usize, row: f32, name: &str, selected: bool| {
            let w = (r.width() + 6.) / n as f32;
            let b = button_response(
                ui,
                rect(r.left() + i as f32 * w, y + row, w - 6., 32.),
                name,
                selected.then_some(BLUE),
            );
            b.widget_info(|| WidgetInfo::selected(Role::RadioButton, b.enabled(), selected, name));
            b.clicked() && !repeating(ui)
        };
        let mut changed = false;
        for (i, (n, name)) in [(1, "1 round"), (32, "32 rounds"), (128, "128 rounds")]
            .into_iter()
            .enumerate()
        {
            if controls(i, 3, 0., name, self.settings.rounds == n) {
                self.settings.rounds = n;
                changed = true;
            }
        }
        for (i, name) in ["Stock", "DCFR+"].into_iter().enumerate() {
            if controls(i, 2, 40., name, self.settings.plus == (i == 1)) {
                self.settings.plus = i == 1;
                changed = true;
            }
        }
        for (i, name) in ["Auto workers", "1 worker"].into_iter().enumerate() {
            if controls(i, 2, 80., name, self.settings.single == (i == 1)) {
                self.settings.single = i == 1;
                changed = true;
            }
        }
        if changed {
            self.error = None;
            self.preview.clear();
            ui.ctx().request_discard("Select training settings");
        }
        self.preview.update(&self.draft, self.settings);
        if self.preview.result.is_none() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(24));
        }
        if let Some(example) = self.preview_panel(ui, desk) {
            self.draft = example;
            self.error = None;
            self.preview.clear();
            self.preview.focus_start = true;
            ui.ctx().request_discard("Load turn example");
            return false;
        }
        let start = r.with_min_y(r.bottom() - 42.);
        if !matches!(self.preview.result, Some(Ok(_))) {
            let message = if self.preview.result.is_none() {
                "Checking setup…"
            } else {
                "Check your inputs or load an example."
            };
            note(ui, start, message, MUTED);
            return false;
        }
        if std::mem::take(&mut self.preview.focus_start) {
            focus(ui, "Start training");
        }
        if button(ui, start, "Start training", Some(MINT))
            && !repeating(ui)
            && let Some(Ok(plan)) = self.preview.result.take()
        {
            self.previous = None;
            let settings = self.settings;
            self.progress.store(0, Ordering::Relaxed);
            let progress = self.progress.clone();
            self.training = Some(plan.workers);
            self.launch(move |stop| {
                Run::train(plan, settings, stop, &progress).map(super::Reply::Run)
            });
            self.stage = None;
            ui.ctx().request_discard("Train turn");
        }
        false
    }

    fn preview_panel(&self, ui: &Ui, area: Rect) -> Option<Draft> {
        panel(ui, area);
        let r = area.shrink(24.);
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(14.), "Train turn", 24., TEXT);
        let cards = parse_board(&self.draft.board).unwrap_or_default();
        if matches!(cards.len(), 4 | 5) {
            readout(
                ui,
                rect(r.left(), r.top() + 44., cards.len() as f32 * 50., 69.),
                "turn cards",
                || card_names(&cards),
            );
            for (i, c) in cards.iter().enumerate() {
                card(
                    ui,
                    rect(r.left() + i as f32 * 50., r.top() + 44., 43., 62.),
                    *c,
                );
            }
        }
        let hint = if self.previous.is_some() {
            "Back to result restores the previous turn. Start training replaces it."
        } else if cards.len() == 4 && matches!(self.preview.result, Some(Err(_))) {
            "Check the message below. If you hit a limit, try fewer hands or rounds."
        } else if cards.len() == 4 {
            "Start training to follow this turn onto a river. Back to solver keeps the original report."
        } else {
            "Enter four cards or load an example below. Back to solver keeps the original report."
        };
        note(
            ui,
            rect(r.left() + 268., r.top() + 44., r.width() - 268., 68.),
            hint,
            BLUE,
        );

        let cost = rect(r.left(), r.top() + 126., r.width(), 108.);
        ui.painter().rect_filled(cost, 10, WELL);
        let b = cost.shrink(16.);
        let line = b.with_max_y(b.top() + 39.);
        let (summary, color) = match &self.preview.result {
            Some(Ok(plan)) => (plan.summary(), MINT),
            Some(Err(_)) if cards.len() == 5 => (
                "Remove the river card to train from this board.".into(),
                TEXT,
            ),
            Some(Err(e)) if e.len() <= 155 => (e.clone(), CORAL),
            Some(Err(_)) => (
                "Check the ranges. Use comma-separated hands such as KK,AKs:0.5.".into(),
                CORAL,
            ),
            None => ("Checking the turn setup…".into(), MUTED),
        };
        note(ui, line, &summary, color);
        note(
            ui,
            b.with_min_y(line.bottom()),
            "The estimate covers training and the final measurement. Auto uses up to 4 workers if every seat has at least 4 hands. Only Train turn uses this setting.",
            MUTED,
        );
        let info = rect(r.left(), r.top() + 249., r.width(), 69.);
        if let Some(error) = &self.error {
            note(ui, info, error, CORAL);
        } else {
            note(
                ui,
                info,
                "All three seats contest the starting pot. No raises, rake or prior side pots. Use one or two bet sizes per street. Bets at 95% of the effective stack or more go all-in. Fixed rounds don’t guarantee equilibrium.",
                TEXT,
            );
        }
        let demo = r.with_min_y(r.bottom() - 164.);
        ui.painter().rect_filled(demo, 10, WELL);
        let b = demo.shrink(16.);
        for (i, (title, tip, name)) in [
            (
                "Try a short call",
                "Bet 5 bb, call 2 bb and call 5 bb. Choose a river to see the side pot.",
                "Load turn example",
            ),
            (
                "Four hands per seat",
                "Try half-pot bets on both streets. Compare Auto with one worker.",
                "Load wider example",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = b.left() + i as f32 * (b.width() + 20.) / 2.;
            heading(ui, pos2(x, b.top() + 11.), title, 19., TEXT);
            note(
                ui,
                rect(x, b.top() + 32., (b.width() - 20.) / 2., 59.),
                tip,
                TEXT,
            );
            if button(ui, rect(x, b.bottom() - 36., 184., 36.), name, Some(BLUE)) && !repeating(ui)
            {
                let mut example = Draft {
                    board: "Qs 8s 4d 2c".into(),
                    pot: "10".into(),
                    stacks: ["11", "2", "11"].map(String::from),
                    ranges: ["KsJs,KhKd:0.25", "8c8d,JsTs,AsTs", "AcAd"].map(String::from),
                    turn: "50".into(),
                    river: "100".into(),
                    ..Draft::default()
                };
                if i == 1 {
                    example.stacks = ["35", "20", "50"].map(String::from);
                    example.ranges = [
                        "KsJs,KhKd:0.25,AhTh,9c9d",
                        "8c8d,JsTs,AsTs,QdJd",
                        "AcAd,QhQc,Th9h,3s3d",
                    ]
                    .map(String::from);
                    example.river = "50".into();
                }
                return Some(example);
            }
        }
        None
    }
}
