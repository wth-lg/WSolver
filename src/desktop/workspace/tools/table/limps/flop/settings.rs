use super::super::methods::name;
use super::{Flop, bb};
use crate::desktop::{fields::named_input, paint::*};
use eframe::egui::*;
use wsolver::table::sampled::six::Rule::{self, *};

#[derive(Clone, Copy)]
pub(super) struct Setup {
    amount: Option<u32>,
    pub(super) rule: Rule,
}
impl Default for Setup {
    fn default() -> Self {
        Self {
            amount: None,
            rule: Linear,
        }
    }
}
impl Setup {
    pub(super) fn half(rule: Rule) -> Self {
        Self { amount: None, rule }
    }

    pub(super) fn bet(self, f: &Flop) -> u32 {
        self.amount.unwrap_or_else(|| f.bet_percent(50).unwrap())
    }
}

pub(super) struct Draft {
    start: Flop,
    text: String,
    rule: Rule,
}

impl Draft {
    pub(super) fn new(current: Setup, f: &Flop) -> Self {
        Self {
            start: f.clone(),
            text: bb(current.bet(f)),
            rule: current.rule,
        }
    }

    fn amount(&self, cap: u32) -> Option<u32> {
        let s = self.text.trim();
        let (a, b) = match s.split_once('.') {
            Some((_, "")) => return None,
            Some(pair) => pair,
            None => (s, ""),
        };
        if !a.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let ticks = a.parse::<u32>().ok()?.checked_mul(2)?;
        let total = match b.trim_end_matches('0') {
            "" => ticks,
            "5" => ticks.checked_add(1)?,
            _ => return None,
        };
        (self.start.game().big_blind.min(cap)..=cap)
            .contains(&total)
            .then_some(total)
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        current: &mut Setup,
    ) -> bool {
        let (title, field) = match self.start.community().len() {
            4 => ("Turn settings", "Turn bet (bb)"),
            5 => ("River settings", "River bet (bb)"),
            _ => ("Flop settings", "Flop bet (bb)"),
        };
        heading(ui, row.left_center(), title, 20., TEXT);
        if button(ui, row.with_min_x(row.right() - 124.), "Cancel", None)
            || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return true;
        }
        panel(ui, left);
        let b = left.shrink(20.);
        let at = |y| b.min + vec2(0., y);
        let pot = self.start.pot() as u32;
        let cap = self.start.remaining()[self.start.first()];
        let title = "One bet size";
        let limit = format!(
            "Pot {} bb   ·   {} bb left for each player",
            bb(pot),
            bb(cap)
        );
        heading(ui, at(15.), title, 23., TEXT);
        label(ui, at(48.), &limit, 15., MUTED);
        readout(ui, b.with_max_y(at(65.).y), "flop cap", || {
            format!("{title}. {limit}.")
        });
        let w = (b.width() + 8.) / 3.;
        for (i, size) in [25, 33, 50, 75, 100, 0].into_iter().enumerate() {
            let amount = if size == 0 {
                cap
            } else {
                self.start.bet_percent(size).unwrap()
            };
            let title = if size == 0 {
                "All-in".into()
            } else {
                format!("{size}% pot")
            };
            let tile = rect(
                b.left() + (i % 3) as f32 * w,
                at(77. + 49. * (i / 3) as f32).y,
                w - 8.,
                41.,
            );
            if button(ui, tile, &title, None) {
                self.text = bb(amount);
                ui.ctx().request_discard("Recalculate the wager");
            }
        }
        heading(ui, at(201.), field, 16., TEXT);
        let input = rect(b.left(), at(219.).y, b.width(), 40.);
        named_input(ui, input, field, field, &mut self.text, false);
        let amount = self.amount(cap);
        let (note, ink) = if let Some(a) = amount {
            let chips = bb(a);
            let behind = bb(cap - a);
            let pot = bb(pot + 2 * a);
            (
                format!(
                    "Bet {chips} bb. If exactly one player calls, the pot becomes {pot} bb. Both have {behind} bb left."
                ),
                MINT,
            )
        } else {
            (
                format!(
                    "Enter {} to {} bb in steps of 0.5. An all-in uses your remaining stack.",
                    bb(cap.min(2)),
                    bb(cap)
                ),
                GOLD,
            )
        };
        let first = b.with_min_y(at(283.).y).with_max_y(at(358.).y);
        paragraph(ui, first, &note, ink);
        readout(ui, first, "new bet", || note.clone());
        let help = "Percentages round to the nearest half blind within the legal range. Anyone can check before the bet. After it, each player can call or fold.";
        let bottom = b.with_min_y(b.bottom() - 79.);
        paragraph(ui, bottom, help, MUTED);
        readout(ui, bottom, "bet scope", || help.into());
        self.methods(ui, side);
        if let Some(a) = amount
            && button(
                ui,
                side.shrink(20.).with_min_y(side.bottom() - 65.),
                "Apply settings",
                Some(MINT),
            )
        {
            *current = Setup {
                amount: Some(a),
                rule: self.rule,
            };
            return true;
        }
        false
    }

    fn methods(&mut self, ui: &Ui, r: Rect) {
        panel(ui, r);
        let b = r.shrink(20.);
        let at = |y| b.min + vec2(0., y);
        let title = "How the solver learns";
        let info = "CFR tracks what each move would have earned and adjusts how often to play it.";
        heading(ui, at(15.), title, 22., TEXT);
        paragraph(ui, b.with_min_y(at(44.).y), info, MUTED);
        readout(ui, b.with_max_y(at(95.).y), "what is regret", || {
            format!("{title}. {info}")
        });
        let w = (b.width() + 8.) / 2.;
        for (i, method) in [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus]
            .into_iter()
            .enumerate()
        {
            let tile = rect(
                b.left() + (i % 2) as f32 * w,
                at(103. + 49. * (i / 2) as f32).y,
                w - 8.,
                41.,
            );
            if button(
                ui,
                tile,
                name(method),
                (method == self.rule).then_some(BLUE),
            ) {
                self.rule = method;
                ui.ctx().request_discard("Change update rule");
            }
        }
        let note = match self.rule {
            Linear => {
                "Our starting choice. Later batches count more for both regret and the final mix."
            }
            Classic => "Each batch counts equally. A move can build up a negative regret total.",
            Plus => {
                "Negative regret totals reset to zero. Later batches count more in the final mix."
            }
            LinearPlus => {
                "Later batches count more for regret and the mix. Negative regret totals reset to zero."
            }
            Discount => "Older regrets fade. Recent batches have more influence on the final mix.",
            DiscountPlus => {
                "Positive regrets fade and negative totals reset to zero. The final mix leans heavily on recent batches."
            }
        };
        let hint = b.with_min_y(at(265.).y).with_max_y(at(338.).y);
        paragraph(ui, hint, note, TEXT);
        readout(ui, hint, "rule choice", || {
            format!("{}. {note}", name(self.rule))
        });
        let scope = match self.start.community().len() {
            4 => {
                "Earlier bets and ranges stay fixed. This turn price assumes everyone checks the river."
            }
            5 => {
                "Earlier bets and ranges stay fixed. A call on the river takes the hand to showdown."
            }
            _ => {
                "This bet size sets the flop only. Practice carries the method forward and bets half the pot on later streets."
            }
        };
        let lower = b.with_min_y(b.bottom() - 128.).with_max_y(b.bottom() - 54.);
        paragraph(ui, lower, scope, MUTED);
        readout(ui, lower, "settings scope", || scope.into());
    }
}
