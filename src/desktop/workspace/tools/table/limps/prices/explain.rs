//! One pair at a time, using the same cards for both actions.
use super::{Action, Chart, bb, signed};
use crate::desktop::{model::class, paint::*};
use eframe::egui::*;
use wsolver::table::sampled::chart::Conditional;

#[derive(Default, Copy, Clone)]
pub(super) struct Pair {
    step: usize,
    reversed: bool,
}

impl Pair {
    fn indices(self, n: usize) -> (usize, usize) {
        // Start with the two raises, or the raise and the call in a single-size pot.
        let (i, j) = (1..n)
            .rev()
            .flat_map(|i| (0..i).rev().map(move |j| (i, j)))
            .nth(self.step)
            .unwrap_or((1, 0));
        if self.reversed { (j, i) } else { (i, j) }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        c: &Chart,
        hand: Option<usize>,
        paid: u32,
        price: u32,
    ) {
        let row = hand.map_or(&c.total, |i| &c.classes[i]);
        let n = c.actions.len();
        let count = n * (n - 1) / 2;
        let (i, j) = self.indices(n);
        let foot = r.with_min_y(r.bottom() - 36.);
        if count > 1 {
            let tag = format!("Pair {} of {count}", self.step + 1);
            heading(ui, foot.left_center(), &tag, 14., MUTED);
            readout(
                ui,
                foot.with_max_x(foot.left() + 92.),
                "pair position",
                || tag.clone(),
            );
            if button(
                ui,
                foot.with_min_x(foot.right() - 127.),
                "Next pair",
                Some(BLUE),
            ) {
                self.step = (self.step + 1) % count;
                self.reversed = false;
                ui.ctx().request_discard("Next comparison");
            }
        }
        let end = foot.right() - if count > 1 { 135. } else { 0. };
        if button(
            ui,
            foot.with_min_x(end - 123.).with_max_x(end),
            "Swap moves",
            None,
        ) {
            self.reversed = !self.reversed;
            ui.ctx().request_discard("Reverse comparison");
        }
        let Some(v) = &row.conditional else {
            let missing = "No paired estimate for these cards on this line. Try another hand or select Whole range.";
            paragraph(ui, r, missing, GOLD);
            readout(ui, r.with_max_y(foot.top()), "missing pair", || {
                missing.into()
            });
            return;
        };
        let target = hand.map_or_else(|| "Whole range".into(), class);
        let mut first = String::new();
        let mut speech = format!(
            "{target}. Net prices include the {} bb already paid. ",
            bb(paid)
        );
        let w = (r.width() - 10.) * 0.5;
        for (col, idx) in [i, j].into_iter().enumerate() {
            let tile = rect(r.left() + col as f32 * (w + 10.), r.top(), w, 78.);
            let ink = [MINT, BLUE][col];
            let (name, add) = match c.actions[idx] {
                Action::Call => ("Call".to_owned(), price - paid),
                Action::Check => ("Check".into(), 0),
                Action::Fold => ("Fold".into(), 0),
                Action::RaiseTo(t) => (
                    format!("{} to {}", if price > 2 { "3-bet" } else { "Raise" }, bb(t)),
                    t - paid,
                ),
            };
            let net = format!("{} bb net", signed(v.values[idx].ticks));
            let cost = format!("Add {} bb", bb(add));
            ui.painter().rect_filled(tile, 9, WELL);
            heading(ui, tile.min + vec2(12., 17.), &name, 16., ink);
            heading(ui, tile.min + vec2(12., 42.), &net, 18., TEXT);
            label(ui, tile.min + vec2(12., 64.), &cost, 14., MUTED);
            speech.push_str(&format!("{name}. {net}. {cost}. "));
            if col == 0 {
                first = name;
            }
        }
        let d = v.difference(i, j).expect("two different legal moves");
        let gap = d.ticks * 0.5;
        let result = if gap.abs() < 0.0005 {
            "Less than 0.001 bb apart".into()
        } else {
            let direction = if gap > 0. { "more" } else { "less" };
            format!("{first} earned {:.3} bb {direction}", gap.abs())
        };
        let se = d.standard_error.map(|x| x * 0.5);
        let noise = se.map_or_else(
            || "Sampling error unavailable".into(),
            |s| format!("Gap standard error   {s:.3} bb"),
        );
        let (meaning, color) = meaning(
            v,
            row.training.counterfactual,
            se.is_some_and(|s| gap.abs() <= 2. * s),
            se.is_some(),
        );
        let scope = if hand.is_some() {
            "Net includes chips already paid."
        } else {
            "Each move is tried with every reaching hand."
        };
        heading(ui, r.min + vec2(0., 100.), &result, 17., TEXT);
        label(ui, r.min + vec2(0., 125.), &noise, 14., MUTED);
        let note = format!("{meaning} {scope} No postflop bets.");
        paragraph(
            ui,
            r.with_min_y(r.top() + 145.).with_max_y(foot.top() - 4.),
            &note,
            color,
        );
        readout(ui, r.with_max_y(foot.top() - 4.), "paired values", || {
            format!("{speech}{result}. {noise}. {note}")
        });
    }
}

fn meaning(v: &Conditional, training: u32, close: bool, known: bool) -> (&'static str, Color32) {
    if v.prefix_fallback + v.actor_fallback + v.suffix_fallback > 0 {
        (
            "Some moves lack training. Treat the comparison with caution.",
            GOLD,
        )
    } else if !known || v.effective_samples < 100. {
        ("Too few effective deals for a clear comparison.", GOLD)
    } else if training < 100 {
        (
            "Few training deals support this hand. The error covers pricing only.",
            GOLD,
        )
    } else if close {
        (
            "Within two standard errors. Sampling noise could change the order.",
            GOLD,
        )
    } else {
        (
            "Over two standard errors apart. More training can change the gap.",
            TEXT,
        )
    }
}
