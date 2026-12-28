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
        if first {
            focus(ui, "Back to solver");
        }
        if escape
            || (button(
                ui,
                r.with_max_y(r.top() + 29.).with_max_x(r.left() + 137.),
                "Back to solver",
                None,
            ) && !repeating(ui))
        {
            return true;
        }
        match self.draft.edit(ui, r, true) {
            Err(e) => self.error = Some(e),
            Ok(true) => self.error = None,
            _ => {}
        }
        if preview(ui, desk, &self.draft, self.error.as_deref()) {
            self.draft = Draft {
                board: "Qs 8s 4d 2c".into(),
                pot: "10".into(),
                stacks: ["11", "2", "11"].map(String::from),
                ranges: ["KsJs,KhKd:0.25", "8c8d,JsTs,AsTs", "AcAd"].map(String::from),
                turn: "50".into(),
                river: "100".into(),
                ..Draft::default()
            };
            self.error = None;
            focus(ui, "Start training");
            ui.ctx().request_discard("Load short call");
            return false;
        }
        let y = r.bottom() - 159.;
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
        if changed {
            self.error = None;
            ui.ctx().request_discard("Select training settings");
        }
        label(
            ui,
            pos2(r.left(), y + 95.),
            "1 worker    ·    Fixed rounds    ·    128 MiB",
            13.,
            MUTED,
        );
        if button(
            ui,
            r.with_min_y(r.bottom() - 42.),
            "Start training",
            Some(MINT),
        ) && !repeating(ui)
        {
            let draft = self.draft.clone();
            let settings = self.settings;
            self.progress.store(0, Ordering::Relaxed);
            let progress = self.progress.clone();
            self.reading = false;
            self.launch(move |stop| {
                Run::train(draft, settings, stop, &progress).map(super::Reply::Run)
            });
            self.stage = None;
            ui.ctx().request_discard("Train turn");
        }
        false
    }
}

fn preview(ui: &Ui, area: Rect, draft: &Draft, error: Option<&str>) -> bool {
    panel(ui, area);
    let r = area.shrink(24.);
    let at = |y| r.min + vec2(0., y);
    heading(ui, at(14.), "Train turn", 24., TEXT);
    let cards = parse_board(&draft.board).unwrap_or_default();
    if matches!(cards.len(), 4 | 5) {
        readout(
            ui,
            rect(r.left(), r.top() + 53., cards.len() as f32 * 50., 69.),
            "turn cards",
            || card_names(&cards),
        );
        for (i, c) in cards.iter().enumerate() {
            card(
                ui,
                rect(r.left() + i as f32 * 50., r.top() + 53., 43., 62.),
                *c,
            );
        }
    }
    let hint = if cards.len() == 4 {
        "Choose Start training to follow this turn onto a river."
    } else {
        "Enter four cards. Remove the river or load the example below."
    };
    note(
        ui,
        rect(r.left() + 268., r.top() + 60., r.width() - 268., 62.),
        hint,
        BLUE,
    );
    note(
        ui,
        rect(r.left(), r.top() + 147., r.width(), 69.),
        "Edit a copy of your setup. Back to solver keeps the original report. Training uses one worker and a fixed round count. Each player starts eligible for the whole pot. No raises, rake or previous side pots.",
        TEXT,
    );
    if let Some(error) = error {
        note(
            ui,
            rect(r.left(), r.top() + 222., r.width(), 80.),
            if error.len() > 180 {
                "Check the ranges. Use comma-separated hands such as KK,AKs:0.5."
            } else {
                error
            },
            CORAL,
        );
    } else {
        note(
            ui,
            rect(r.left(), r.top() + 222., r.width(), 80.),
            "Use one or two opening sizes per street, in percent of pot. Bets at 95% of the effective stack or more go all-in. If training exceeds the limit, use fewer hands or rounds.",
            MUTED,
        );
    }
    let demo = r.with_min_y(r.bottom() - 166.);
    ui.painter().rect_filled(demo, 10, WELL);
    let b = demo.shrink(17.);
    heading(ui, b.min + vec2(0., 12.), "Try a short call", 19., TEXT);
    note(
        ui,
        b.with_min_y(b.top() + 37.),
        "Load the example, then start training. Bet 5 bb, call 2 bb with the short stack and call 5 bb. Pick a river to see who can win each pot.",
        TEXT,
    );
    button(
        ui,
        rect(b.left(), b.bottom() - 36., 182., 36.),
        "Load turn example",
        Some(BLUE),
    ) && !repeating(ui)
}
