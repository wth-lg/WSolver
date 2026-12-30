//! Prices use fresh proposals shared by all actions at one decision.
mod explain;
use super::{Action, Profile, Screen, action_color, bb, class, rate};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::sampled::six::{Chart, Sampling};

pub(super) struct Prices {
    profile: Arc<Profile>,
    open: bool,
    pair: Option<explain::Pair>,
    pub(super) all: bool,
    node: Option<usize>,
    screen: Screen<Chart>,
}
impl Drop for Prices {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Prices {
    pub(super) fn new(profile: &Arc<Profile>) -> Self {
        Self {
            profile: profile.clone(),
            open: false,
            pair: None,
            all: false,
            node: None,
            screen: Screen::First,
        }
    }
    pub(super) fn show(&mut self, ui: &Ui, r: Rect, node: usize, hand: usize) -> bool {
        let tab = rect(r.right() - 132., r.top(), 132., 36.);
        if button(
            ui,
            tab,
            if self.open {
                "Show moves"
            } else {
                "Compare EV"
            },
            Some(BLUE),
        ) {
            self.open = !self.open;
            self.pair = None;
            ui.ctx().request_discard("Toggle action values");
        }
        if !self.open {
            if matches!(self.screen, Screen::Running(_)) {
                self.screen.stop();
                self.node = None;
            }
            return false;
        }
        let b = r.with_min_y(r.top() + 123.);
        let header = b.with_max_y(b.top() + 36.);
        let body = b.with_min_y(header.bottom() + 10.);
        let mut all = self.all;
        let mut pair = if self.node == Some(node) {
            self.pair
        } else {
            None
        };
        let state = self.profile.tree().node(node).unwrap();
        let paid = state.bets()[state.actor().unwrap()];
        let price = state.bets().iter().copied().max().unwrap();
        if let Some(c) = self.measure(ui, header, body, node) {
            let w = (b.width() - 16.) / 3.;
            for (i, name) in [format!("Hand   ·   {}", class(hand)), "Whole range".into()]
                .iter()
                .enumerate()
            {
                let tile = rect(b.left() + i as f32 * (w + 8.), b.top(), w, 36.);
                if button(ui, tile, name, (all == (i == 1)).then_some(MINT)) {
                    all = i == 1;
                    ui.ctx().request_discard("Change EV scope");
                }
            }
            if button(
                ui,
                header.with_min_x(header.right() - w),
                if pair.is_some() {
                    "All prices"
                } else {
                    "Explain EV"
                },
                if pair.is_some() { None } else { Some(BLUE) },
            ) {
                pair = if pair.is_some() {
                    None
                } else {
                    Some(explain::Pair::default())
                };
                ui.ctx().request_discard("Read a pair of prices");
            }
            let selected = (!all).then_some(hand);
            if let Some(pair) = &mut pair {
                pair.show(ui, body, c, selected, paid, price)
            } else {
                draw(ui, body, c, selected)
            }
        }
        self.all = all;
        self.pair = pair;
        true
    }

    // Both screens price the same profile. Cache one decision and load it only on demand.
    pub(super) fn measure(
        &mut self,
        ui: &Ui,
        header: Rect,
        body: Rect,
        node: usize,
    ) -> Option<&Chart> {
        if self.node != Some(node) {
            self.screen.stop();
        }
        if self.screen.running(
            ui,
            header,
            body,
            "Measuring EV…",
            "Trying each move on fresh deals",
        ) {
            return None;
        }
        if self.node != Some(node) {
            let profile = self.profile.clone();
            self.node = Some(node);
            self.screen = Screen::launch(move |cancel| {
                profile
                    .study_chart(node, cancel)?
                    .ok_or("Measurement stopped.".into())
            });
            ui.ctx().request_discard("Measure this line");
        } else if let Screen::Error(e) = &self.screen {
            paragraph(ui, body, e, GOLD);
            readout(ui, body, "price error", || e.clone());
            if button(ui, header, "Try again", Some(MINT)) {
                self.node = None;
                ui.ctx().request_repaint();
            }
        } else if let Screen::Ready(c) = &self.screen {
            return Some(c);
        }
        None
    }
}

pub(super) fn signed(t: f64) -> String {
    if t.abs() < 0.001 {
        "0.000".to_owned()
    } else {
        format!("{:+.3}", t / 2.)
    }
}

fn frequency(p: f64) -> String {
    if p > 0. && p < 0.001 {
        if p < 0.000000005 {
            "<0.000001%".to_owned()
        } else {
            format!("{:.6}%", p * 100.)
        }
    } else if p > 1. {
        "over 100% (noise)".into()
    } else {
        rate(p)
    }
}

fn draw(ui: &Ui, r: Rect, c: &Chart, hand: Option<usize>) {
    let scope = hand.map_or_else(|| "Whole range".to_owned(), class);
    let row = hand.map_or(&c.total, |i| &c.classes[i]);
    let Some(v) = &row.conditional else {
        let msg = "These deals gave no estimate here. Try another hand or the whole range. A missing price is unknown.";
        paragraph(ui, r.with_min_y(r.top() + 12.), msg, GOLD);
        readout(ui, r, "missing EV", || msg.into());
        return;
    };
    let (reference, base) = super::reference(&c.actions);
    let contrast = format!("vs {base}");
    let col = |f: f32, y: f32| pos2(r.left() + r.width() * f - 9., r.top() + y);
    heading(ui, r.min + vec2(9., 14.), "Move", 14., MUTED);
    for (x, h) in [(0.48, "Net bb"), (0.76, contrast.as_str()), (1., "Gap SE")] {
        right(ui, col(x, 14.), h, 14., MUTED);
    }
    let step = if c.actions.len() == 4 { 32. } else { 41. };
    let mut spoken = format!("Estimated values for {scope}, in big blinds. ");
    for (i, &a) in c.actions.iter().enumerate() {
        let name = match a {
            Action::Fold => "Fold".into(),
            Action::Call => "Call".into(),
            Action::Check => "Check".into(),
            Action::RaiseTo(t) => format!("Raise to {}", bb(t)),
        };
        let net = signed(v.values[i].ticks);
        let (gap, se) = if i == reference {
            ("Base".into(), "—".into())
        } else {
            let pair = v.difference(i, reference).unwrap();
            (
                signed(pair.ticks),
                pair.standard_error
                    .map_or_else(|| "n/a".into(), |s| format!("{:.3}", s / 2.)),
            )
        };
        let top = 32. + i as f32 * step;
        let tile = rect(r.left(), r.top() + top, r.width(), step - 5.);
        ui.painter().rect_filled(tile, 7, WELL);
        heading(
            ui,
            tile.left_center() + vec2(9., 0.),
            &name,
            15.,
            action_color(&c.actions, a),
        );
        for (x, s) in [(0.48, &net), (0.76, &gap), (1., &se)] {
            right(ui, col(x, top + (step - 5.) * 0.5), s, 15., TEXT);
        }
        spoken += &format!("{name}, net {net}. ");
        if i != reference {
            spoken += &format!("Difference from {base} {gap}, standard error {se}. ");
        }
    }
    let mut y = 32. + c.actions.len() as f32 * step + 12.;
    if let [.., Action::RaiseTo(small), Action::RaiseTo(large)] = c.actions.as_slice() {
        let i = c.actions.len() - 1;
        let pair = v.difference(i, i - 1).unwrap();
        let gap = signed(pair.ticks);
        let se = pair
            .standard_error
            .map_or_else(|| "n/a".to_owned(), |s| format!("{:.3}", s / 2.));
        let name = format!("{} minus {} bb", bb(*large), bb(*small));
        heading(ui, r.min + vec2(9., y), &name, 15., TEXT);
        right(ui, col(0.76, y), &gap, 15., TEXT);
        right(ui, col(1., y), &se, 15., TEXT);
        spoken += &format!("{name}, difference {gap}, standard error {se}. ");
        y += 24.;
    }
    let method = match c.sampling {
        Sampling::Uniform => "Uniform",
        Sampling::Focused => "Focused",
        Sampling::Balanced => "Mixed draws",
    };
    let source = format!(
        "{method}   ·   {} accepted   ·   {:.0} effective here",
        c.interval.accepted, v.effective_samples
    );
    let odds = c.line_probability.map_or_else(
        || "Unknown line frequency".into(),
        |p| format!("Estimated line frequency   {}", frequency(p)),
    );
    label(ui, r.min + vec2(0., y), &source, 14., TEXT);
    label(ui, r.min + vec2(0., y + 20.), &odds, 14., MUTED);
    let (caution, ink) = if v.prefix_fallback + v.actor_fallback + v.suffix_fallback > 0 {
        ("Includes untrained moves. ", GOLD)
    } else if v.effective_samples < 100. {
        ("Thin sample. ", GOLD)
    } else if row.training.counterfactual < 100 {
        ("Sparse training. ", GOLD)
    } else if c.line_probability.is_some_and(|p| p < 0.0001) {
        ("Rare line. ", GOLD)
    } else {
        ("", MUTED)
    };
    let scope = if hand.is_some() {
        "Net EV includes blinds."
    } else {
        "Each price assumes every hand takes that move. Net EV includes blinds."
    };
    let note = format!(
        "{caution}{scope} Gap SE is the standard error on test deals only. No postflop bets."
    );
    paragraph(ui, r.with_min_y(r.top() + y + 36.), &note, ink);
    readout(ui, r, "values", || {
        format!("{spoken}{source}. {odds}. {note}")
    });
}
