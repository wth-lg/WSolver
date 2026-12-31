use super::{Rule, Spot, explanation, key, name, select};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::external::Refit;

#[derive(Clone, Copy)]
pub(super) struct Setup {
    pub rule: Option<Rule>,
    pub batches: u32,
    pub refit: Refit,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            rule: None,
            batches: 64,
            refit: Refit::Thin,
        }
    }
}

fn label_for(v: Refit) -> &'static str {
    match v {
        Refit::Never => "First solve only",
        Refit::Thin => "Sparse moves",
        Refit::Always => "Every move",
    }
}
impl Setup {
    pub fn summary(self) -> String {
        let follows = self.rule.map_or_else(
            || "Earlier play follows the reply rule".to_owned(),
            |r| format!("Earlier play stays on {}", name(r)),
        );
        format!(
            "{follows} with {} batches per solve. {}.",
            self.batches,
            label_for(self.refit)
        )
    }

    pub fn show(&mut self, ui: &Ui, head: Rect, b: Rect, spot: &Spot, rule: Rule) -> Option<bool> {
        heading(ui, head.left_center(), "Earlier play", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 177.),
            "Keep earlier options",
            Some(MINT),
        ) || key(ui, Key::Enter)
        {
            return Some(true);
        }
        if button(
            ui,
            rect(head.right() - 327., head.top(), 140., 36.),
            "Cancel",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(false);
        }
        let x = b.center().x;
        let a = b.with_max_x(x - 6.);
        let c = b.with_min_x(x + 6.);
        panel(ui, a);
        panel(ui, c);
        let r = a.shrink(20.);
        let at = |y| r.min + vec2(0., y);
        let line = |y| r.with_min_y(r.top() + y);
        heading(ui, at(11.), "Which ranges do you face?", 18., TEXT);
        let why = "Earlier bets and folds tell us which cards each player may still have. Pick a rule here to keep those ranges fixed as you try different reply rules.";
        paragraph(ui, line(43.).with_max_y(r.top() + 122.), why, MUTED);
        if button(
            ui,
            line(132.).with_max_y(r.top() + 170.),
            "Follow the reply rule",
            self.rule.is_none().then_some(MINT),
        ) {
            self.rule = None;
        }
        select(
            ui,
            line(180.),
            &[
                Rule::Linear,
                Rule::Discount,
                Rule::Classic,
                Rule::Plus,
                Rule::DiscountPlus,
                Rule::LinearPlus,
            ]
            .map(Some),
            &mut self.rule,
            3,
            |v| name(v.unwrap()).into(),
        );
        let current = self.rule.unwrap_or(rule);
        let selected = if self.rule.is_none() {
            format!("Following {}", name(current))
        } else {
            format!("Fixed at {}", name(current))
        };
        heading(ui, at(303.), &selected, 18., MINT);
        let help = explanation(current);
        paragraph(ui, line(333.), help, TEXT);
        readout(ui, r, "preflop fixed rule", || {
            format!("{why} {selected}. {help}")
        });
        let r = c.shrink(20.);
        let at = |y| r.min + vec2(0., y);
        let line = |y| r.with_min_y(r.top() + y);
        heading(ui, at(11.), "Batches per earlier solve", 18., TEXT);
        select(
            ui,
            line(42.),
            &[16, 64, 256, 1024],
            &mut self.batches,
            4,
            |n| n.to_string(),
        );
        heading(ui, at(119.), "Which moves to revisit", 18., TEXT);
        select(
            ui,
            line(146.),
            &[Refit::Never, Refit::Thin, Refit::Always],
            &mut self.refit,
            3,
            |v| label_for(v).into(),
        );
        let help = match self.refit {
            Refit::Never => {
                "Use one calculation from the opening move. Rare actions can have very few observations."
            }
            Refit::Thin => {
                "Revisit a move when unobserved hands contribute over 0.5% of its weight, or hands with fewer than eight updates contribute over 25%."
            }
            Refit::Always => {
                "Recalculate before every move using the ranges from all earlier actions. This can take longer."
            }
        };
        paragraph(ui, line(205.).with_max_y(r.top() + 295.), help, TEXT);
        let n = spot.line.len();
        let count = match self.refit {
            Refit::Never => "1".to_string(),
            Refit::Thin if n > 1 => format!("1 to {n}"),
            _ => n.to_string(),
        };
        let size = format!(
            "{count} earlier solve{}   ·   {} batches each",
            if count == "1" { "" } else { "s" },
            self.batches
        );
        heading(ui, at(321.), &size, 17., MINT);
        let tip = "Keep the table, earlier rule, batch count and revisit choice unchanged for a fair comparison of reply rules.";
        paragraph(ui, line(358.), tip, MUTED);
        readout(ui, r, "preflop refit", || {
            format!("{}. {help} {size}. {tip}", label_for(self.refit))
        });
        None
    }
}
