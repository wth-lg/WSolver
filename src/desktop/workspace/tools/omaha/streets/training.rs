use super::{super::method::selected, draft::Draft, spots::Work};
use crate::desktop::{
    model::{Compact as Rule, schedule_name},
    paint::*,
};
use eframe::egui::*;
use wsolver::equity::omaha::postflop::navigation::UpdateOrder;

pub(super) const RULES: [Rule; 9] = [
    Rule::Stock,
    Rule::Hs15,
    Rule::Hs30,
    Rule::CfrPlus,
    Rule::DcfrPlus,
    Rule::Dcfr,
    Rule::PcfrPlus,
    Rule::PdcfrPlus,
    Rule::Half,
];

pub(super) enum Choice {
    Apply,
    Compare,
    Discard,
}

#[derive(Clone, Copy)]
pub(super) struct Training {
    pub method: Rule,
    pub order: UpdateOrder,
}

impl Default for Training {
    fn default() -> Self {
        Self {
            method: Rule::Stock,
            order: UpdateOrder::Simultaneous,
        }
    }
}

pub(super) fn hint(rule: Rule) -> &'static str {
    match rule {
        Rule::Stock => {
            "Start here. Recent rounds count more, so the strategy can adjust as both players learn."
        }
        Rule::Hs15 => "The solver changes how much it remembers as it approaches your round limit.",
        Rule::Hs30 => {
            "Early rounds lose weight faster than with HS-15. Keep the round limit the same when comparing runs."
        }
        Rule::CfrPlus => {
            "Clears negative regret after each round. Round 10 counts twice as much as round 5 in the average."
        }
        Rule::DcfrPlus => {
            "Clears negative regret and favors recent rounds. Try it on a river with raises."
        }
        Rule::Dcfr => {
            "Remembers when a move performed worse than the strategy as a whole. Older results fade over time."
        }
        Rule::PcfrPlus => {
            "Forecasts the next round by repeating the latest gain or loss for each move. Try it on a simple river."
        }
        Rule::PdcfrPlus => {
            "Combines a forecast with extra weight on recent play. It can learn a bluff quickly and take longer on wider ranges."
        }
        Rule::Half => {
            "Uses half the PCFR+ forecast. Compare it with PCFR+ to see whether a smaller adjustment helps."
        }
    }
}

pub(super) fn order_name(order: UpdateOrder) -> &'static str {
    match order {
        UpdateOrder::Simultaneous => "Simultaneous",
        UpdateOrder::Alternating => "Alternating",
    }
}

fn order_hint(order: UpdateOrder) -> &'static str {
    match order {
        UpdateOrder::Simultaneous => {
            "Both players respond to the strategies in place at the start of each round."
        }
        UpdateOrder::Alternating => {
            "The first player adjusts. The second responds to that change in the same round. Each round takes extra work."
        }
    }
}

impl Training {
    pub fn summary(self) -> String {
        format!(
            "{}  ·  {}",
            schedule_name(self.method.schedule()),
            order_name(self.order)
        )
    }

    fn controls(&mut self, ui: &mut Ui, run: Option<Work>) -> Option<Choice> {
        let rerun = run.is_some();
        let (_, r) = ui.allocate_space(vec2(520., 442.));
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(12.), "Training method", 22., TEXT);
        let tip = if run == Some(Work::Timed) {
            "Compare for 30 s each or re-solve for 5 min. Timers finish a round."
        } else {
            "Compare methods with the same hands, bets and gap goal."
        };
        label(ui, at(40.), tip, 15., MUTED);
        readout(
            ui,
            rect(r.left(), at(28.).y, r.width(), 24.),
            "training limits",
            || tip.to_owned(),
        );
        for (i, method) in RULES.into_iter().enumerate() {
            let start = at(61. + (i / 3) as f32 * 44.) + vec2((i % 3) as f32 * 176., 0.);
            if selected(
                ui,
                Rect::from_min_size(start, vec2(168., 36.)),
                schedule_name(method.schedule()),
                hint(method),
                self.method == method,
            ) {
                self.method = method;
            }
        }
        let help = Rect::from_min_size(at(196.), vec2(r.width(), 60.));
        ui.painter().rect_filled(help, 8, WELL);
        paragraph(ui, help.shrink2(vec2(13., 10.)), hint(self.method), TEXT);
        heading(ui, at(281.), "Seat updates", 18., TEXT);
        for (i, order) in [UpdateOrder::Simultaneous, UpdateOrder::Alternating]
            .into_iter()
            .enumerate()
        {
            let start = at(302.) + vec2(i as f32 * 264., 0.);
            if selected(
                ui,
                Rect::from_min_size(start, vec2(256., 36.)),
                order_name(order),
                order_hint(order),
                self.order == order,
            ) {
                self.order = order;
            }
        }
        paragraph(
            ui,
            r.with_min_y(at(350.).y).with_max_y(at(393.).y),
            order_hint(self.order),
            MUTED,
        );
        if rerun {
            if button(
                ui,
                rect(r.left(), r.bottom() - 38., 172., 38.),
                "Compare all 9",
                Some(BLUE),
            ) {
                return Some(Choice::Compare);
            }
        } else {
            label(ui, at(423.), "Apply, then choose Solve game.", 14., MUTED);
        }
        if button(
            ui,
            rect(r.right() - 226., r.bottom() - 38., 104., 38.),
            "Discard",
            None,
        ) {
            return Some(Choice::Discard);
        }
        button(
            ui,
            rect(r.right() - 110., r.bottom() - 38., 110., 38.),
            if rerun { "Re-solve" } else { "Apply" },
            Some(MINT),
        )
        .then_some(Choice::Apply)
    }

    pub(super) fn dialog(&mut self, ctx: &Context, run: Option<Work>) -> Option<Choice> {
        let frame = Frame::new().fill(PANEL).inner_margin(24).corner_radius(16);
        let modal = Modal::new(Id::unique("Omaha training method"))
            .frame(frame)
            .show(ctx, |ui| self.controls(ui, run));
        if modal.should_close() {
            Some(Choice::Discard)
        } else {
            modal.inner
        }
    }
}

impl Draft {
    pub fn pick_training(&mut self, ctx: &Context) -> bool {
        let Some(choice) = &mut self.picker else {
            return false;
        };
        let Some(apply) = choice.dialog(ctx, None) else {
            return false;
        };
        let apply = matches!(apply, Choice::Apply);
        if apply {
            self.training = *choice;
        }
        self.picker = None;
        ctx.request_discard("Close training method");
        apply
    }
}
