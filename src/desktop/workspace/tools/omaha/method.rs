use super::Draft;
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::equity::omaha::river::Schedule;

pub(super) const RULES: [(Option<Schedule>, &str, &str); 7] = [
    (
        None,
        "Quick",
        "Original river method. Use it to replay the two smaller examples.",
    ),
    (
        Some(Schedule::DcfrPlus),
        "DCFR+",
        "Favors recent rounds and resets negative regrets. Used by All hands.",
    ),
    (
        Some(Schedule::Dcfr),
        "DCFR",
        "Remembers when an action did worse than the strategy as a whole.",
    ),
    (
        Some(Schedule::CfrPlus),
        "CFR+",
        "Resets negative regrets and gives round 10 twice the weight of 5.",
    ),
    (
        Some(Schedule::Stock),
        "Stock",
        "Uses the same discount rule as the standard multi-street solver.",
    ),
    (
        Some(Schedule::Hs15),
        "HS 15",
        "Changes the discount as you approach your planned round limit.",
    ),
    (
        Some(Schedule::Hs30),
        "HS 30",
        "Like HS 15, with more weight on the most recent rounds.",
    ),
];

pub(super) fn selected(ui: &Ui, r: Rect, title: &str, info: &str, active: bool) -> bool {
    let b = button_response(ui, r, title, active.then_some(MINT));
    b.widget_info(|| WidgetInfo::selected(Role::RadioButton, b.enabled(), active, title));
    ui.ctx().accesskit_node_builder(b.id, |node| {
        node.set_selected(active);
        node.set_description(info);
    });
    b.clicked() && !active
}

impl Draft {
    pub fn method_label(&self) -> &'static str {
        RULES
            .iter()
            .find(|(rule, _, _)| self.schedule == *rule)
            .expect("selectable method")
            .1
    }

    pub fn method_title(&self) -> String {
        let name = self.method_label();
        match self.seconds {
            Some(n) => format!("{name}  ·  {n} s"),
            None => format!("Method  ·  {name}"),
        }
    }

    pub fn options(&mut self, ui: &Ui, desk: Rect, open: &mut bool) -> bool {
        panel(ui, desk);
        let r = desk.shrink(22.);
        let at = |y| pos2(r.left(), r.top() + y);
        let mut changed = false;
        heading(ui, at(16.), "Solver settings", 22., TEXT);
        if button(
            ui,
            rect(r.right() - 96., r.top(), 96., 32.),
            "Done",
            Some(BLUE),
        ) {
            *open = false;
        }
        label(
            ui,
            at(54.),
            "Compare runs one solve per method. Each gets the same cards, bets and limits.",
            14.,
            MUTED,
        );
        let step = ((r.height() - 216.) / 7.).min(65.);
        for (i, (rule, title, help)) in RULES.into_iter().enumerate() {
            let y = r.top() + 79. + i as f32 * step;
            let area = rect(r.left(), y, 116., step - 7.);
            if selected(ui, area, title, help, self.method_label() == title) {
                self.schedule = rule;
                changed = true;
            }
            label(ui, area.right_center() + vec2(14., 0.), help, 14., TEXT);
        }
        let y = r.top() + 79. + 7. * step + 19.;
        heading(ui, pos2(r.left(), y), "Time limit", 16., TEXT);
        let width = (r.width() - 32.) / 5.;
        for (i, (seconds, title)) in [
            (None, "Off"),
            (Some(1), "1 second"),
            (Some(5), "5 seconds"),
            (Some(15), "15 seconds"),
            (Some(60), "1 minute"),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(r.left() + i as f32 * (width + 8.), y + 20., width, 34.);
            if selected(
                ui,
                area,
                title,
                "Time limit for a river solve",
                self.seconds == seconds,
            ) {
                self.seconds = seconds;
                changed = true;
            }
        }
        let help = "At the time limit, finish the current round and measure the gap. This can take a little longer. Cancel discards the solve.";
        let note = r.with_min_y(y + 68.);
        paragraph(ui, note, help, MUTED);
        readout(ui, note, "Omaha time limit", || help.to_owned());
        changed
    }
}

pub(super) fn compare_button(ui: &Ui, desk: Rect) -> bool {
    let r = desk.shrink(22.);
    button(
        ui,
        rect(r.right() - 257., r.top(), 151., 32.),
        "Compare all 7",
        None,
    )
}
