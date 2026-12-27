use super::draft::Draft;
use crate::desktop::{model::schedule_name, paint::*};
use eframe::egui::*;
use wsolver::equity::omaha::postflop::{Schedule, navigation::UpdateOrder};

#[derive(Clone, Copy)]
pub(super) struct Training {
    pub schedule: Schedule,
    pub order: UpdateOrder,
}

impl Default for Training {
    fn default() -> Self {
        Self {
            schedule: Schedule::Stock,
            order: UpdateOrder::Simultaneous,
        }
    }
}

fn order_name(order: UpdateOrder) -> &'static str {
    match order {
        UpdateOrder::Simultaneous => "Simultaneous",
        UpdateOrder::Alternating => "Alternating",
    }
}

impl Training {
    pub fn summary(self) -> String {
        format!(
            "{}  ·  {}",
            schedule_name(self.schedule),
            order_name(self.order)
        )
    }

    fn controls(&mut self, ui: &mut Ui) -> bool {
        let (_, r) = ui.allocate_space(vec2(488., 356.));
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(11.), "Training method", 21., TEXT);
        label(
            ui,
            at(40.),
            "Choose how the solver weighs past rounds as it learns.",
            15.,
            MUTED,
        );
        for (i, method) in [
            Schedule::Stock,
            Schedule::Hs15,
            Schedule::Hs30,
            Schedule::CfrPlus,
            Schedule::DcfrPlus,
            Schedule::Dcfr,
        ]
        .into_iter()
        .enumerate()
        {
            let start = at(60. + (i / 3) as f32 * 42.) + vec2((i % 3) as f32 * 166., 0.);
            let active = std::mem::discriminant(&self.schedule) == std::mem::discriminant(&method);
            if button(
                ui,
                Rect::from_min_size(start, vec2(156., 34.)),
                schedule_name(method),
                active.then_some(BLUE),
            ) {
                self.schedule = method;
            }
        }
        let hint = match self.schedule {
            Schedule::Stock => "The default gives recent rounds more weight in the average.",
            Schedule::Hs15 => "The weights change as you approach the round limit.",
            Schedule::Hs30 => "Earlier rounds lose weight more quickly than with HS-15.",
            Schedule::CfrPlus => "In the average, round 2 gets twice the weight of round 1.",
            Schedule::DcfrPlus => "In the average, round 2 gets 16 times the weight of round 1.",
            Schedule::Dcfr => "In the average, round 2 gets four times the weight of round 1.",
        };
        label(ui, at(156.), hint, 14., TEXT);
        heading(ui, at(197.), "Seat updates", 18., TEXT);
        for (i, order) in [UpdateOrder::Simultaneous, UpdateOrder::Alternating]
            .into_iter()
            .enumerate()
        {
            let start = at(218.) + vec2(i as f32 * 249., 0.);
            if button(
                ui,
                Rect::from_min_size(start, vec2(239., 34.)),
                order_name(order),
                (order == self.order).then_some(BLUE),
            ) {
                self.order = order;
            }
        }
        let description = match self.order {
            UpdateOrder::Simultaneous => {
                "Both players adjust to the strategies in place at the start of each round."
            }
            UpdateOrder::Alternating => {
                "OOP adjusts first. IP then responds to that new strategy in the same round. This takes extra work."
            }
        };
        paragraph(
            ui,
            r.with_min_y(at(265.).y).with_max_y(at(311.).y),
            description,
            MUTED,
        );
        label(
            ui,
            at(337.),
            "Use Solve game to run your choices.",
            13.,
            MUTED,
        );
        if button(
            ui,
            rect(r.right() - 226., r.bottom() - 38., 104., 38.),
            "Discard",
            None,
        ) {
            ui.close();
        }
        button(
            ui,
            rect(r.right() - 110., r.bottom() - 38., 110., 38.),
            "Apply",
            Some(MINT),
        )
    }
}

impl Draft {
    pub fn pick_training(&mut self, ctx: &Context) -> bool {
        let Some(choice) = &mut self.picker else {
            return false;
        };
        let frame = Frame::new().fill(PANEL).inner_margin(24).corner_radius(16);
        let modal = Modal::new(Id::unique("Omaha training method"))
            .frame(frame)
            .show(ctx, |ui| choice.controls(ui));
        if modal.should_close() || modal.inner {
            if modal.inner {
                self.training = *choice;
            }
            self.picker = None;
            ctx.request_discard("Close training method");
        }
        modal.inner
    }
}
