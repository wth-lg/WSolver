use super::super::options;
use super::*;
use wsolver::{
    postflop::update::Predictive,
    table::external::{Rule, board::Algorithm},
};

pub(super) fn name(method: Algorithm) -> &'static str {
    match method {
        Algorithm::Base(r) => options::name(r),
        Algorithm::Stock => "Stock DCFR",
        Algorithm::Hs15 => "HS-15",
        Algorithm::Hs30 => "HS-30",
        Algorithm::Predictive(Predictive::PcfrPlus) => "PCFR+",
        Algorithm::Predictive(Predictive::PdcfrPlus) => "PDCFR+",
        Algorithm::Predictive(Predictive::Half) => "Half prediction",
    }
}

fn note(method: Algorithm) -> &'static str {
    match method {
        Algorithm::Base(Rule::Linear) => {
            "Give more weight to later batches. This is a useful starting point in the flop examples."
        }
        Algorithm::Base(r) => options::explanation(r),
        Algorithm::Stock => {
            "Discount old regrets and restart the average at powers of four. The same rule also appears in the postflop lab."
        }
        Algorithm::Hs15 => {
            "Change the discounts during the solve. Early on, the average strongly favors the newest decisions."
        }
        Algorithm::Hs30 => {
            "Start with a more aggressive preference for recent decisions than HS-15. Both depend on the planned number of batches."
        }
        Algorithm::Predictive(Predictive::PcfrPlus) => {
            "Use the last change in regret to predict the next one. Clip negative totals and give later strategies more weight."
        }
        Algorithm::Predictive(Predictive::PdcfrPlus) => {
            "Combine the latest change in regret with discounting. Emphasize the final batches more strongly than PCFR+."
        }
        Algorithm::Predictive(Predictive::Half) => {
            "Use half the predicted change. This experimental variant keeps the same averaging rule as PCFR+."
        }
    }
}

impl Budget {
    pub(super) fn select(&mut self, ui: &Ui, head: Rect, area: Rect, live: usize, stage: usize) {
        heading(ui, head.left_center(), "How the solver learns", 19., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 175.),
            "Review options",
            Some(MINT),
        ) || key(ui, Key::Escape)
        {
            self.choosing = false;
            ui.ctx().request_discard("Review board options");
            return;
        }
        if button(
            ui,
            rect(head.right() - 354., head.top(), 169., head.height()),
            "Use automatic",
            self.method.is_none().then_some(BLUE),
        ) {
            self.method = None;
            ui.ctx()
                .request_discard("Restore the default for this street");
        }
        let items = [
            Rule::Linear.into(),
            Rule::Classic.into(),
            Rule::Plus.into(),
            Rule::LinearPlus.into(),
            Rule::Discount.into(),
            Rule::DiscountPlus.into(),
            Algorithm::Stock,
            Algorithm::Hs15,
            Algorithm::Hs30,
            Algorithm::Predictive(Predictive::PcfrPlus),
            Algorithm::Predictive(Predictive::PdcfrPlus),
            Algorithm::Predictive(Predictive::Half),
        ];
        panel(ui, area);
        let b = area.shrink(23.);
        let pos = |x, y| b.min + vec2(x, y);
        let intro = "Auto picks a method for each street. A manual choice stays on for later cards until you return to Auto.";
        label(ui, pos(0., 12.), intro, 15., TEXT);
        let w = (b.width() + 9.) / 4.;
        for (i, m) in items.into_iter().enumerate() {
            let x = b.left() + (i % 4) as f32 * w;
            let y = b.top() + 50. + (i / 4) as f32 * 59.;
            if button(
                ui,
                rect(x, y, w - 9., 49.),
                name(m),
                (m == self.current(live, stage)).then_some(BLUE),
            ) {
                self.method = Some(m);
                ui.ctx().request_discard("Choose the update");
            }
        }
        let detail = b.with_min_y(b.top() + 246.);
        ui.painter().rect_filled(detail, 12, WELL);
        let p = detail.shrink(22.);
        let method = self.current(live, stage);
        let title = self.describe(live, stage);
        let text = note(method);
        let scope = if self.method.is_none()
            && live == 4
            && stage == 5
            && self.checked_four
            && self.counts(live).0 == 128
        {
            "Four players checked twice. At 128 batches, Half prediction left less room to improve on most test boards. Other games can favor a different method."
        } else if self.method.is_none() && live == 4 && stage == 5 {
            "Linear CFR is the starting point here. With four players, Auto uses Half prediction only at 128 batches after two rounds of checks at a table of four or six."
        } else if self.method.is_none() && live > 3 {
            "Linear CFR is the starting point for this many players. Try another method to see how the result changes."
        } else if self.method.is_none() && live == 3 && stage > 3 {
            "With three players, longer tests favored Linear CFR on the turn and Half prediction on the river. Shorter studies use PDCFR+. Other boards can favor a different method."
        } else if self.method.is_none() && live == 2 && stage == 4 {
            "In local tests, longer studies favored Linear CFR after a check, bet and call, and Stock DCFR after two checks. Preview uses Half prediction. Other sizes can change the result."
        } else if self.method.is_none() {
            "Based on local comparisons on sample boards. Results depend on the cards, the game and the number of batches."
        } else {
            "Prediction uses the last local regret for each move. All seats update together after each batch. Run a longer study before relying on a small difference."
        };
        heading(ui, p.min + vec2(0., 10.), &title, 18., MINT);
        paragraph(ui, p.with_min_y(p.top() + 39.), text, TEXT);
        paragraph(ui, p.with_min_y(p.top() + 97.), scope, MUTED);
        readout(ui, p, "method", || {
            format!("{intro} Selected {title}. {text} {scope}")
        });
    }
}
