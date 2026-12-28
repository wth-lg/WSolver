use super::{
    Draft,
    report::{cards, grouped},
    solve::amount,
};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::equity::omaha::river::{self, Plan};

pub(super) struct Preview {
    plan: Plan,
    rounds: u32,
    pot: f64,
    stack: f64,
}

impl Preview {
    pub fn new(draft: &Draft) -> Result<Self, String> {
        let req = draft.request()?;
        let spot = req.spot();
        let rounds = req.options.max_iterations;
        Ok(Self {
            plan: river::plan(spot, rounds)?,
            rounds,
            pot: spot.pot,
            stack: spot.stack,
        })
    }
    pub fn allowed(&self) -> u32 {
        self.plan.max_iterations
    }
    pub fn over_budget(&self) -> bool {
        self.rounds > self.allowed()
    }

    pub fn show(&self, ui: &Ui, desk: Rect, draft: &Draft) -> bool {
        let p = self.plan;
        let over = self.over_budget();
        let (title, highlight) = if over {
            ("Too many rounds", GOLD)
        } else {
            ("Ready to study", MINT)
        };
        let r = desk.shrink(24.);
        let at = |y| pos2(r.left(), r.top() + y);
        panel(ui, desk);
        heading(ui, at(15.), title, 22., highlight);
        right(
            ui,
            r.right_top() + vec2(0., 15.),
            format!(
                "{}  ·  {} rounds",
                draft.method_label(),
                grouped(self.rounds as usize)
            ),
            14.,
            TEXT,
        );
        cards(ui, at(57.), 46., &p.board, &[]);
        let side = at(69.) + vec2(289., 0.);
        heading(
            ui,
            side,
            format!("Pot {} chips", amount(self.pot)),
            17.,
            TEXT,
        );
        label(
            ui,
            side + vec2(0., 35.),
            format!("{} chips behind", amount(self.stack)),
            15.,
            MUTED,
        );
        let w = (r.width() - 20.) / 3.;
        for (i, (name, value)) in [
            ("OOP hands", grouped(p.hands[0])),
            ("IP hands", grouped(p.hands[1])),
            ("Bet sizes after caps", p.sizes.to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(r.left() + i as f32 * (w + 10.), r.top() + 147., w, 77.);
            ui.painter().rect_filled(area, 9, WELL);
            label(ui, area.min + vec2(14., 20.), name, 14., MUTED);
            heading(ui, area.min + vec2(14., 51.), value, 22., TEXT);
        }
        label(
            ui,
            at(246.),
            "Counts exclude board cards. Hands that share a card cannot play against each other.",
            14.,
            MUTED,
        );
        let bytes = p.estimated_bytes;
        let memory = if bytes < 1 << 20 {
            format!("{} KiB", bytes.div_ceil(1024))
        } else {
            format!("{} MiB", bytes.div_ceil(1 << 20))
        };
        let limit = grouped(self.allowed() as usize);
        let info = rect(r.left(), r.top() + 276., r.width(), 87.);
        heading(
            ui,
            info.min + vec2(0., 10.),
            format!("Up to {limit} rounds"),
            17.,
            TEXT,
        );
        right(
            ui,
            info.right_top() + vec2(0., 10.),
            format!("About {memory} for solver data"),
            14.,
            MUTED,
        );
        let help = if over {
            "Use fewer rounds, narrow one range or remove a bet size. The estimate covers solver data only. The app needs additional memory."
        } else {
            "Choose Solve river to see which actions earn the most. The estimate covers solver data only. The app needs additional memory."
        };
        paragraph(ui, info.with_min_y(info.top() + 33.), help, MUTED);
        readout(ui, r.with_max_y(info.bottom()), "Omaha preview", || {
            let sizes = if p.sizes == 1 {
                "bet size"
            } else {
                "bet sizes"
            };
            format!(
                "{title}. River {}. Pot {}, stack {}. {} OOP hands, {} IP hands, {} {sizes} after caps. Up to {limit} rounds. About {memory} for solver data. {help}",
                card_names(&p.board),
                self.pot,
                self.stack,
                p.hands[0],
                p.hands[1],
                p.sizes
            )
        });
        ui.painter()
            .hline(r.x_range(), r.bottom() - 106., Stroke::new(1., LINE));
        let last = r.with_min_y(r.bottom() - 86.);
        if over {
            label(
                ui,
                last.left_center(),
                "Keep these cards and bets",
                15.,
                TEXT,
            );
            let apply = rect(last.right() - 228., last.center().y - 21., 228., 42.);
            button(ui, apply, &format!("Use {limit} rounds"), Some(MINT))
        } else {
            heading(
                ui,
                last.min + vec2(0., 11.),
                "How to enter hands",
                16.,
                MINT,
            );
            paragraph(
                ui,
                last.with_min_y(last.top() + 33.),
                "Use * for all hands or AcAd* for every hand containing both aces. You can also list hands with weights, like QhQdJh3s:0.5,AsKsQcJc.",
                TEXT,
            );
            false
        }
    }
}
