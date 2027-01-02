use super::*;
use wsolver::postflop::update::METHODS;

#[derive(Clone, Copy)]
pub(super) struct Tuning {
    pub index: usize,
    pub rounds: u32,
    pub goal: Option<u16>,
    pub workers: usize,
    pub mb: usize,
}

impl Tuning {
    pub fn new(workers: usize) -> Self {
        Self {
            index: METHODS.iter().position(|m| m.2 == "dcfr-plus").unwrap(),
            rounds: 64,
            goal: None,
            workers,
            mb: 8192,
        }
    }

    pub fn target(self, pot: u32) -> Option<f64> {
        self.goal.map(|bp| f64::from(pot) * f64::from(bp) / 10000.)
    }

    pub fn goal(self) -> Option<String> {
        self.goal.map(|bp| format!("{}%", f64::from(bp) / 100.))
    }

    pub fn label(self) -> &'static str {
        METHODS[self.index].1
    }
    pub fn bytes(self) -> usize {
        self.mb << 20
    }

    fn description(self) -> &'static str {
        match METHODS[self.index].2 {
            "stock" => {
                "The original discount schedule used by WSolver. Earlier results count less as the solver learns."
            }
            "hs-15" | "hs-30" => {
                "Changes the weight of earlier rounds as the solve progresses. Try the same round count when comparing these two methods."
            }
            "cfr-plus" => {
                "Keeps only positive accumulated regrets. A useful baseline for comparing methods on this board."
            }
            "dcfr-plus" => {
                "Discounts earlier results and keeps positive regrets. A good starting point for both streets."
            }
            "dcfr" => {
                "Keeps positive and negative regrets, with different discounts for each. Useful when testing the effect of clipping."
            }
            "pcfr-plus" => {
                "Uses the latest move values to predict the next round. This can also overreact when prices change."
            }
            "pdcfr-plus" => {
                "Combines a prediction for the next round with discounts on older results."
            }
            _ => {
                "Uses half the prediction when choosing the next strategy. Compare its gap with the full prediction."
            }
        }
    }

    pub fn show(&mut self, ui: &Ui, head: Rect, area: Rect, need: usize) -> Option<bool> {
        heading(ui, head.left_center(), "Solve settings", 20., TEXT);
        let cancel = button(
            ui,
            rect(head.right() - 315., head.top(), 132., head.height()),
            "Cancel",
            None,
        ) || key(ui, Key::Escape);
        let apply = button(
            ui,
            head.with_min_x(head.right() - 173.),
            "Keep settings",
            Some(MINT),
        );
        let x = area.center().x;
        let (left, right) = (area.with_max_x(x - 7.), area.with_min_x(x + 7.));
        panel(ui, left);
        panel(ui, right);
        let b = left.shrink(22.);
        let pos = |y| b.left_top() + vec2(0., y);
        heading(ui, pos(10.), "Learning method", 18., TEXT);
        label(
            ui,
            pos(40.),
            "Start with DCFR+. Compare the gap after solving.",
            15.,
            MUTED,
        );
        let w = (b.width() + 9.) / 3.;
        let h = (b.height() * 0.138).min(76.);
        for (j, &(_, name, _)) in METHODS.iter().enumerate() {
            let tile = rect(
                b.left() + (j % 3) as f32 * w,
                b.top() + 73. + (j / 3) as f32 * h,
                w - 9.,
                h - 9.,
            );
            if button(ui, tile, name, (self.index == j).then_some(MINT)) {
                self.index = j;
                ui.ctx().request_discard("Select the learning method");
            }
        }
        let detail = pos(3. * h + 111.).y;
        heading(ui, pos2(b.left(), detail), self.label(), 17., MINT);
        paragraph(ui, b.with_min_y(detail + 20.), self.description(), TEXT);
        readout(ui, left, "method help", || {
            format!("{}. {}", self.label(), self.description())
        });
        let b = right.shrink(22.);
        let mut rounds = self.rounds as usize;
        let row = |idx: f32, title: &str, values: &[usize], chosen: &mut usize, suffix: &str| {
            let y = b.top() + 10. + idx * (b.height() * 0.194).min(119.);
            heading(ui, pos2(b.left(), y), title, 16., TEXT);
            let w = (b.width() + 8.) / values.len() as f32;
            for (i, &v) in values.iter().enumerate() {
                let r = rect(b.left() + w * i as f32, y + 22., w - 8., 43.);
                let value = if suffix == " MiB" && v >= 2048 {
                    format!("{} GiB", v / 1024)
                } else {
                    format!("{v}{suffix}")
                };
                let response = keyed_button(
                    ui,
                    r,
                    &value,
                    (*chosen == v).then_some(MINT),
                    ("joint setting", title, v),
                );
                response.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("{title} {value}"))
                });
                if response.clicked() {
                    *chosen = v;
                    ui.ctx().request_discard("Update the solver settings");
                }
            }
        };
        row(0., "Rounds", &[16, 32, 64, 128, 256, 512], &mut rounds, "");
        self.rounds = rounds as u32;
        row(
            1.,
            "CPU workers",
            &[1, 2, 4, 6, 8, 12, 16],
            &mut self.workers,
            "",
        );
        row(
            2.,
            "Training memory",
            &[256, 512, 1024, 2048, 4096, 8192],
            &mut self.mb,
            " MiB",
        );
        let y = b.top() + 10. + 3. * (b.height() * 0.194).min(119.);
        heading(
            ui,
            pos2(b.left(), y),
            "Stop at a local gap (% of pot)",
            16.,
            TEXT,
        );
        let w = (b.width() + 8.) / 5.;
        for (i, goal) in [None, Some(50), Some(10), Some(5), Some(1)]
            .into_iter()
            .enumerate()
        {
            let name = goal.map_or_else(
                || "Off".to_string(),
                |bp| format!("{}%", f64::from(bp) / 100.),
            );
            let cell = rect(b.left() + w * i as f32, y + 22., w - 8., 43.);
            if button(ui, cell, &name, (self.goal == goal).then_some(MINT)) {
                self.goal = goal;
                ui.ctx().request_discard("Set a local accuracy goal");
            }
        }
        let minimum = need.div_ceil(1 << 20);
        if (1..=wsolver::MAX_SOLVE_MIB).contains(&minimum) {
            let y = b.top() + 10. + 2. * (b.height() * 0.194).min(119.);
            let action = rect(b.right() - 153., y - 15., 153., 30.);
            if button(
                ui,
                action,
                &format!("Use {minimum} MiB"),
                (self.mb == minimum).then_some(MINT),
            ) || key(ui, Key::U)
            {
                self.mb = minimum;
                ui.ctx().request_discard("Fit this turn and river");
            }
        }
        let fit = need <= self.bytes();
        let value = format!(
            "Needs {:.1} MiB    ·    {}",
            need as f64 / 1048576.,
            if fit { "Fits" } else { "Over limit" }
        );
        let at = b.bottom() - 81.;
        crate::desktop::paint::right(
            ui,
            pos2(b.right(), at),
            format!("Limit {} MiB", self.mb),
            15.,
            MUTED,
        );
        heading(
            ui,
            pos2(b.left(), at),
            &value,
            16.,
            if fit { MINT } else { GOLD },
        );
        let note=self.goal().map_or_else(||"Use all rounds and check the local gap at the end.".into(),|goal|format!("Check every 8 rounds. Stop at {goal} or after {} rounds, whichever comes first.",self.rounds));
        paragraph(ui, b.with_min_y(at + 20.), &note, MUTED);
        readout(ui, right, "joint limits", || {
            format!(
                "{} rounds. {} workers. Limit {} MiB. {value}. {note}",
                self.rounds, self.workers, self.mb
            )
        });
        if cancel {
            Some(false)
        } else if apply {
            Some(true)
        } else {
            None
        }
    }
}
