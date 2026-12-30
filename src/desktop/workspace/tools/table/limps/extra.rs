//! Compare two policies at the first decision of a separate local study.
mod read;
mod replies;
mod test;
use super::{
    Action, FULL, Profile, Screen, action_color, bb, class, color, example, methods,
    prices::{Prices, signed},
    raise_label, range, rate,
};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::sampled::six::Comparison;

#[derive(Default)]
pub(super) struct Extra {
    pub open: bool,
    original: bool,
    guide: read::Guide,
    walk: Option<replies::Walk>,
    focus: bool,
    screen: Screen<Arc<Comparison>>,
    test: test::Test,
}

impl Drop for Extra {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Extra {
    pub fn start(&mut self, profile: &Arc<Profile>, node: usize) {
        self.open = true;
        self.walk = None;
        self.test.open = false;
        self.guide = read::Guide::default();
        self.focus = true;
        self.original = false;
        if matches!(&self.screen, Screen::Ready(c) if c.original.node == node
                && std::ptr::eq(c.continuation.original(), profile.as_ref()))
        {
            return;
        }
        self.test = test::Test::default();
        self.screen.stop();
        let p = profile.clone();
        self.screen = Screen::launch(move |cancel| {
            p.compare_from(node, cancel)?
                .map(Arc::new)
                .ok_or("Comparison stopped.".into())
        });
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        hand: &mut usize,
        prices: &mut Prices,
    ) {
        if self.test.open
            && let Screen::Ready(c) = &self.screen
        {
            self.test.show(ui, row, left, side, c);
            self.focus = true;
            return;
        }
        if self.screen.running(
            ui,
            row,
            left.union(side),
            "Extra training…",
            "Training from here and testing both strategies on the same cards",
        ) {
            return;
        }
        heading(ui, row.left_center(), "Extra training", 20., TEXT);
        let back = button(ui, row.with_min_x(row.right() - 135.), "Back to pot", None);
        let escape = ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if escape && let Some(w) = &mut self.walk {
            if !w.previous() {
                self.walk = None;
            }
            self.focus = true;
            ui.ctx().request_discard("Step back through replies");
            return;
        }
        if escape && self.guide.open && self.guide.samples {
            self.guide.samples = false;
            ui.ctx().request_discard("Return to hand explanation");
            return;
        }
        if escape && self.guide.open {
            self.guide.open = false;
            self.focus = true;
            ui.ctx().request_discard("Return to both prices");
            return;
        }
        if back || escape {
            self.open = false;
            ui.ctx().request_discard("Keep the original game");
            return;
        }
        let c = match &self.screen {
            Screen::Ready(c) => c,
            Screen::Error(e) => {
                panel(ui, left.union(side));
                let b = left.shrink(24.);
                paragraph(ui, b, e, GOLD);
                readout(ui, b, "extra error", || e.clone());
                return;
            }
            _ => return,
        };
        let local = &c.continuation;
        let profile = local.original();
        let root = local.root();
        let node = profile.tree().node(root).unwrap();
        for (i, (label, before)) in [("Original grid", true), ("New grid", false)]
            .into_iter()
            .enumerate()
        {
            let r = rect(
                row.left() + 165. + i as f32 * 126.,
                row.top(),
                120.,
                row.height(),
            );
            if button(ui, r, label, (self.original == before).then_some(BLUE)) {
                self.original = before;
                self.focus = true;
                ui.ctx().request_discard("Change grid strategy");
            }
        }
        let top = row
            .with_min_x(row.left() + 435.)
            .with_max_x(row.right() - 146.);
        let settings = format!(
            "{} extra deals   ·   {} updates   ·   {}",
            local.accepted(),
            local.options().batches,
            methods::name(profile.rule())
        );
        let mut info = top.with_max_x(top.right() - 157.);
        if self.walk.is_none() {
            let test = info.with_min_x(info.right() - 110.);
            info = info.with_max_x(test.left() - 8.);
            if button(ui, test, "Test both", Some(BLUE)) {
                self.test.start(c);
                ui.ctx().request_discard("Test these strategies");
                return;
            }
        }
        let label_text = if info.width() >= 340. {
            settings.clone()
        } else if info.width() < 234. {
            methods::name(profile.rule()).to_owned()
        } else {
            format!(
                "{} deals   ·   {}",
                local.accepted(),
                methods::name(profile.rule())
            )
        };
        label(ui, info.left_center(), &label_text, 14., MUTED);
        readout(ui, info, "extra run", || settings.clone());
        let action = if self.walk.is_some() {
            "See prices"
        } else {
            "Follow replies"
        };
        if button(ui, top.with_min_x(top.right() - 146.), action, Some(MINT)) {
            self.walk = if self.walk.is_some() {
                None
            } else {
                Some(replies::Walk::new(*hand))
            };
            self.focus = true;
            ui.ctx().request_discard("Inspect this continuation");
            return;
        }
        if let Some(w) = &mut self.walk {
            w.show(ui, [left, side], c, self.original, &mut self.focus);
            return;
        }

        let d = if self.original {
            profile.decision(root)
        } else {
            local.decision(root)
        }
        .unwrap();
        range(ui, left, node, d, hand, std::mem::take(&mut self.focus));
        details(ui, side, c, *hand, &mut self.guide, prices);
    }
}

fn details(
    ui: &Ui,
    side: Rect,
    c: &Comparison,
    h: usize,
    guide: &mut read::Guide,
    prices: &mut Prices,
) {
    panel(ui, side);
    let r = side.shrink(18.);
    let at = |x, y| r.min + vec2(x, y);
    let end = |i: usize, y| at(r.width() * [0.63, 1.][i] - 9., y);
    let cards = example(h);
    for (i, id) in cards.into_iter().enumerate() {
        card(ui, rect(r.left() + i as f32 * 38., r.top(), 34., 48.), id);
    }
    let base = &c.original;
    let hand = format!("{}   ·   {}", class(h), FULL[base.actor]);
    heading(ui, at(86., 12.), &hand, 18., TEXT);
    let node = c.continuation.original().tree().node(base.node).unwrap();
    let pot = bb(node.bets().iter().sum());
    let paid = bb(node.bets()[base.actor]);
    let stakes = format!("Pot {pot} bb   ·   {paid} bb already in");
    label(ui, at(86., 37.), &stakes, 15., MUTED);
    let tab = rect(r.right() - 119., r.top() + 4., 119., 38.);
    let action = if guide.open {
        "Show numbers"
    } else {
        "Explain hand"
    };
    if button(ui, tab, action, Some(BLUE)) {
        guide.open = !guide.open;
        guide.samples = false;
        ui.ctx().request_discard("Read this comparison");
    }
    if guide.open {
        readout(
            ui,
            r.with_max_y(r.top() + 48.).with_max_x(tab.left() - 3.),
            "explained hand",
            || format!("{hand}. Sample cards, {}. {stakes}.", card_names(&cards)),
        );
        guide.show(ui, r.with_min_y(r.top() + 62.), c, h, prices);
        return;
    }
    let rows = [&base.classes[h], &c.retrained.classes[h]];
    let mut spoken = format!("{hand}. Sample cards, {}. {stakes}. ", card_names(&cards));
    heading(ui, at(8., 77.), "Training deals", 14., MUTED);
    for (i, name) in ["Original", "Trained here"].into_iter().enumerate() {
        let count = rows[i].training.counterfactual;
        let ink = if count < 100 { GOLD } else { TEXT };
        right(ui, end(i, 77.), format!("{name}   {count}"), 14., ink);
        spoken.push_str(&format!("{name} {count} supporting deals. "));
    }
    heading(ui, at(8., 109.), "Move", 14., MUTED);
    for i in 0..2 {
        right(ui, end(i, 109.), "Use %     Net bb", 14., MUTED);
    }
    let mut notes = [false; 2];
    let mut effective = None;
    let step = if base.actions.len() == 4 { 38. } else { 49. };
    for (j, &a) in base.actions.iter().enumerate() {
        let name = match a {
            Action::Fold => "Fold".into(),
            Action::Call => "Call".into(),
            Action::Check => "Check".into(),
            Action::RaiseTo(n) => format!("Raise to {}", bb(n)),
        };
        let top = 127. + j as f32 * step;
        let ink = action_color(&base.actions, a);
        ui.painter()
            .rect_filled(rect(r.left(), r.top() + top, r.width(), step - 5.), 8, WELL);
        heading(ui, at(8., top + (step - 5.) * 0.5), &name, 15., ink);
        spoken.push_str(&format!("{name}. "));
        for (i, row) in rows.iter().enumerate() {
            let v = row.conditional.as_ref();
            let net = v.map_or_else(|| "—".into(), |q| signed(q.values[j].ticks));
            let trained = row.training.counterfactual > 0;
            let d = if i == 0 {
                c.continuation.original().decision(base.node)
            } else {
                c.continuation.decision(base.node)
            }
            .unwrap();
            let p = d.classes[h].strategy()[j];
            let freq = if trained { rate(p) } else { "—".into() };
            let width = r.width() * 0.32;
            let idx = end(i, top + (step - 13.) * 0.5);
            let left = idx.x - width;
            label(ui, pos2(left, idx.y), &freq, 15., TEXT);
            right(ui, idx, &net, 15., TEXT);
            let bar = rect(left, idx.y + 13., width, 4.);
            ui.painter().rect_filled(bar, 2, LINE);
            if trained && p > 0. {
                ui.painter()
                    .rect_filled(bar.with_max_x(left + width * p as f32), 2, ink);
            }
            let who = ["Original", "Trained here"][i];
            spoken.push_str(&format!("{who} {freq}, net {net} bb. "));
            if let Some(q) = v {
                effective = Some(q.effective_samples);
                notes[i] = q.prefix_fallback + q.actor_fallback + q.suffix_fallback > 0;
            }
        }
    }

    let passive = base
        .actions
        .iter()
        .position(|a| matches!(a, Action::Call | Action::Check))
        .unwrap();
    let vs = if base.actions[passive] == Action::Check {
        "check"
    } else {
        "call"
    };
    let mut y = 140. + step * base.actions.len() as f32;
    heading(ui, at(8., y), format!("vs {vs}"), 14., MUTED);
    for i in 0..2 {
        right(ui, end(i, y), "Gap bb  ±  SE", 14., MUTED);
    }
    for (j, &a) in base.actions.iter().enumerate() {
        if j == passive {
            continue;
        }
        y += 25.;
        let name = raise_label(&base.actions, a);
        heading(ui, at(8., y), &name, 15., action_color(&base.actions, a));
        spoken.push_str(&format!("{name} minus {vs}. "));
        for (i, row) in rows.iter().enumerate() {
            let pair = row
                .conditional
                .as_ref()
                .and_then(|q| q.difference(j, passive));
            let s = pair.map_or_else(
                || "—".into(),
                |x| {
                    let se = x
                        .standard_error
                        .map_or_else(|| "n/a".into(), |t| format!("{:.3}", t / 2.));
                    format!("{} ± {se}", signed(x.ticks))
                },
            );
            right(ui, end(i, y), &s, 15., TEXT);
            spoken.push_str(&format!("{} {s}. ", ["Original", "Trained here"][i]));
        }
    }
    let support = match effective {
        None => "No price on these deals.".into(),
        Some(n) if notes.contains(&true) => {
            format!("{n:.0} effective deals. Includes untrained moves.")
        }
        Some(n) if n < 100. => format!("{n:.0} effective deals. Thin sample."),
        Some(n) => format!("{n:.0} effective deals for this hand."),
    };
    let warn = notes.contains(&true) || effective.is_none_or(|n| n < 100.);
    label(
        ui,
        at(8., y + 34.),
        &support,
        14.,
        if warn { GOLD } else { TEXT },
    );
    let note = "Earlier moves stay fixed. Everyone can adapt from here. SE measures sampling noise only. No postflop bets.";
    paragraph(ui, r.with_min_y(r.top() + y + 51.), note, MUTED);
    readout(ui, r, "training comparison", || {
        format!("{spoken}{support} {note}")
    });
}
