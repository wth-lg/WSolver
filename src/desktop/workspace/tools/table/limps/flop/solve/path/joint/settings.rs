use super::{Size, bb, key};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::postflop::update::{METHODS, Method, Predictive as Pred, Schedule};

#[derive(Clone, Copy)]
pub(super) struct Config {
    pub method: Method,
    pub rounds: u32,
    river: u16,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            method: Schedule::DcfrPlus.into(),
            rounds: 100,
            river: 50,
        }
    }
}

fn explain(method: Method) -> &'static str {
    use Method::*;
    use Schedule::*;
    match method {
        Standard(DcfrPlus) => {
            "Our starting choice. DCFR+ gave the smallest gap after 100 rounds on all nine turns we tried with a river bet. Results can change on other boards."
        }
        Standard(CfrPlus) => {
            "CFR+ resets negative regrets to zero and gives later rounds more weight when averaging the strategy."
        }
        Standard(Stock) => {
            "Our original Hold’em rule. Old regrets fade, and the final mix weights recent rounds more heavily than standard DCFR."
        }
        Standard(Dcfr) => {
            "DCFR keeps signed regret totals. It discounts old losses more than old gains and gives recent rounds more say in the final mix."
        }
        Standard(Hs15) => {
            "Compared with Stock, early choices fade faster. The strength of the discount changes with the number of rounds left."
        }
        Standard(Hs30) => {
            "Like HS-15, with a stronger initial discount on early choices. This can help the average adapt more quickly."
        }
        Predictive(Pred::PcfrPlus) => {
            "PCFR+ adds a forecast based on the most recent change in regret. It can react faster when a trend continues."
        }
        Predictive(Pred::PdcfrPlus) => {
            "PDCFR+ combines a forecast with fading regrets. Recent rounds have a strong influence on the final mix."
        }
        Predictive(Pred::Half) => {
            "An experimental rule. It uses half the forecast from PCFR+ so one update has less influence on the prediction."
        }
    }
}

impl Config {
    pub fn name(self) -> &'static str {
        METHODS.iter().find(|m| m.0 == self.method).unwrap().1
    }
    pub fn price(self) -> Size {
        if self.river == 0 {
            Size::AllIn
        } else {
            Size::Pot(self.river * 100)
        }
    }
    pub fn amount(self) -> String {
        if self.river == 0 {
            "All-in".to_string()
        } else {
            format!("{}% pot", self.river)
        }
    }
    pub(super) fn show(&mut self, ui: &mut Ui, row: Rect, area: Rect, bet: u32) -> Option<bool> {
        heading(ui, row.left_center(), "River options", 20., TEXT);
        if button(ui, row.with_min_x(row.right() - 145.), "Discard", None) || key(ui, Key::Escape) {
            return Some(false);
        }
        if button(
            ui,
            rect(row.right() - 310., row.top(), 155., row.height()),
            "Use defaults",
            None,
        ) {
            *self = Self::default();
        }
        let a = area.with_max_x(area.center().x - 7.);
        let b = area.with_min_x(area.center().x + 7.);
        panel(ui, a);
        panel(ui, b);
        let a = a.shrink(21.);
        let b = b.shrink(21.);
        let at = |y| a.min + vec2(0., y);
        let right = |y| b.min + vec2(0., y);
        let info = format!("Turn bet stays at {} bb. No raises or rake.", bb(bet));
        heading(ui, at(14.), "If a river bet is possible", 21., TEXT);
        label(ui, at(46.), &info, 15., MUTED);
        readout(ui, a.with_max_y(at(60.).y), "current turn", || {
            format!("If a river bet is possible. {info}")
        });
        let width = (a.width() + 8.) / 4.;
        for (i, (pct, title)) in [
            (33, "33% pot"),
            (50, "50% pot"),
            (75, "75% pot"),
            (100, "Pot"),
            (125, "125% pot"),
            (150, "150% pot"),
            (200, "2× pot"),
            (0, "All-in"),
        ]
        .into_iter()
        .enumerate()
        {
            let p = at(69. + (i / 4) as f32 * 49.) + vec2((i % 4) as f32 * width, 0.);
            if button(
                ui,
                Rect::from_min_size(p, vec2(width - 8., 41.)),
                title,
                (pct == self.river).then_some(MINT),
            ) {
                self.river = pct;
                ui.ctx().request_discard("Change the next bet");
            }
        }
        let scope = "Either player may bet up to the chips left. In the second game both players must check the river.";
        let r = a.with_min_y(at(175.).y).with_max_y(at(235.).y);
        paragraph(ui, r, scope, MUTED);
        readout(ui, r, "river bet", || {
            format!("{} selected. {scope}", self.amount())
        });
        heading(ui, at(261.), "Rounds per game", 19., TEXT);
        for (i, n) in [25, 50, 100, 250].into_iter().enumerate() {
            let p = at(285.) + vec2(i as f32 * width, 0.);
            if button(
                ui,
                Rect::from_min_size(p, vec2(width - 8., 41.)),
                &n.to_string(),
                (n == self.rounds).then_some(MINT),
            ) {
                self.rounds = n;
                ui.ctx().request_discard("Change rounds");
            }
        }
        let hint = "More rounds take longer. Compare the gaps to see if the extra time helped. A smaller gap means less room to improve across all hands.";
        let r = a.with_min_y(at(345.).y);
        paragraph(ui, r, hint, MUTED);
        readout(ui, r, "rounds", || {
            format!("{} rounds per game. {hint}", self.rounds)
        });
        heading(ui, right(14.), "How the strategy learns", 21., TEXT);
        let width = (b.width() + 8.) / 3.;
        for (i, &(m, label, _)) in METHODS.iter().enumerate() {
            let p = right(48. + (i / 3) as f32 * 49.) + vec2((i % 3) as f32 * width, 0.);
            if button(
                ui,
                Rect::from_min_size(p, vec2(width - 8., 41.)),
                label,
                (m == self.method).then_some(BLUE),
            ) {
                self.method = m;
                ui.ctx().request_discard("Change update rule");
            }
        }
        let help = b.with_min_y(right(201.).y).with_max_y(right(314.).y);
        let detail = explain(self.method);
        paragraph(ui, help, detail, TEXT);
        readout(ui, help, "compare rule", || {
            format!("{} selected. {detail}", self.name())
        });
        let line = format!(
            "{}   ·   {} rounds   ·   {}",
            self.name(),
            self.rounds,
            self.amount()
        );
        let run = b.with_min_y(b.bottom() - 46.);
        heading(ui, run.left_top() - vec2(0., 29.), &line, 16., MINT);
        readout(ui, run.translate(vec2(0., -52.)), "next options", || {
            line.clone()
        });
        if button(ui, run, "Compare again", Some(MINT)) || key(ui, Key::Enter) {
            return Some(true);
        }
        None
    }
}
