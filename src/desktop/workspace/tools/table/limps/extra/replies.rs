//! Inspect both profiles without changing the line used for pricing.
use super::{Action, Comparison, FULL, action_color, bb, class, color, example, range, rate};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::{Node, sampled::six::Class};

pub(super) struct Walk {
    hand: usize,
    path: Vec<(usize, Action)>,
}

impl Walk {
    pub fn new(hand: usize) -> Self {
        Self { hand, path: vec![] }
    }
    pub fn previous(&mut self) -> bool {
        self.path.pop().is_some()
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        panels: [Rect; 2],
        c: &Comparison,
        original: bool,
        focus: &mut bool,
    ) {
        let [left, side] = panels;
        let local = &c.continuation;
        let p = local.original();
        let mut n = p.tree().node(local.root()).unwrap();
        for &(seat, a) in &self.path {
            n = n.play(seat, a).unwrap();
        }
        panel(ui, side);
        let r = side.shrink(18.);
        let at = |y| r.min + vec2(0., y);
        let head = if let Some(&(i, a)) = self.path.last() {
            format!(
                "{} {}",
                FULL[i],
                match a {
                    Action::Call => "called",
                    Action::Check => "checked",
                    Action::Fold => "folded",
                    Action::RaiseTo(_) => "raised",
                }
            )
        } else {
            "Pick the first move".into()
        };
        heading(ui, at(18.), &head, 16., MUTED);
        readout(
            ui,
            r.with_max_x(r.right() - 218.).with_max_y(r.top() + 36.),
            "reply history",
            || head.clone(),
        );
        if !self.path.is_empty() {
            let undo = button(
                ui,
                rect(r.right() - 211., r.top(), 112., 36.),
                "Undo reply",
                None,
            );
            let reset = button(
                ui,
                rect(r.right() - 92., r.top(), 92., 36.),
                "Restart",
                None,
            );
            if undo || reset {
                if reset {
                    self.path.clear();
                } else {
                    self.previous();
                }
                *focus = true;
                ui.ctx().request_discard("Step back");
                return;
            }
        }
        let Some(actor) = n.actor() else {
            self.history(ui, left, r, n);
            return;
        };
        let before = p.decision(n.index()).unwrap();
        let after = local.decision(n.index()).unwrap();
        range(
            ui,
            left,
            n,
            if original { before } else { after },
            &mut self.hand,
            std::mem::take(focus),
        );
        let rows = [&before.classes[self.hand], &after.classes[self.hand]];
        let seen = rows.map(|r| r.coverage.counterfactual);
        let cards = example(self.hand);
        for (i, id) in cards.into_iter().enumerate() {
            card(
                ui,
                rect(r.left() + 38. * i as f32, r.top() + 56., 34., 48.),
                id,
            );
        }
        let title = format!("{} to act   ·   {}", FULL[actor], class(self.hand));
        let support = format!("Deals     {} original   ·   {} new", seen[0], seen[1]);
        heading(ui, at(67.) + vec2(86., 0.), &title, 18., TEXT);
        label(
            ui,
            at(92.) + vec2(86., 0.),
            &support,
            14.,
            if seen.iter().any(|&n| n < 100) {
                GOLD
            } else {
                MUTED
            },
        );
        readout(
            ui,
            r.with_min_y(at(52.).y).with_max_y(at(108.).y),
            "reply cards",
            || format!("{title}. Example cards, {}. {support}.", card_names(&cards)),
        );
        let step = self.actions(ui, r, n, rows, original, focus);
        let help = "Change is in percentage points. Gold flags fewer than 100 supporting deals. A dash means none. Sample cards just select a row. Each seat keeps its own range.";
        let tip = r.with_min_y(at(164. + step * before.actions.len() as f32).y);
        paragraph(ui, tip, help, MUTED);
        readout(ui, tip, "reply help", || help.into());
    }
    fn history(&self, ui: &Ui, left: Rect, r: Rect, n: Node<'_>) {
        let at = |y| r.min + vec2(0., y);
        outcome(ui, left, n);
        heading(ui, at(72.), "Moves since extra training", 18., TEXT);
        for (i, &(s, a)) in self.path.iter().enumerate() {
            let y = 111. + 32. * i as f32;
            let name = match a {
                Action::Fold => "Fold".into(),
                Action::Call => "Call".into(),
                Action::Check => "Check".into(),
                Action::RaiseTo(x) => format!("Raise to {} bb", bb(x)),
            };
            label(ui, at(y), FULL[s], 16., TEXT);
            right(ui, at(y) + vec2(r.width(), 0.), &name, 16., color(a));
            readout(
                ui,
                rect(r.left(), r.top() + y - 15., r.width(), 30.),
                ("played", i),
                || format!("{}. {name}.", FULL[s]),
            );
        }
    }
    fn actions(
        &mut self,
        ui: &Ui,
        r: Rect,
        n: Node<'_>,
        rows: [&Class; 2],
        original: bool,
        focus: &mut bool,
    ) -> f32 {
        let at = |y| r.min + vec2(0., y);
        let actor = n.actor().unwrap();
        let seen = rows.map(|r| r.coverage.counterfactual);
        let cols = [0.56, 0.755, 0.966].map(|x| r.width() * x);
        for (x, h) in cols.into_iter().zip(["Original", "New", "Change"]) {
            right(ui, at(137.) + vec2(x, 0.), h, 14., MUTED);
        }
        let actions: Vec<_> = n.choices().map(|(a, _)| a).collect();
        let step = if actions.len() == 4 {
            ((r.height() - 228.) / 4.).min(71.)
        } else {
            71.
        };
        for (i, (a, next)) in n.choices().enumerate() {
            let name = match a {
                Action::Fold => "Fold".into(),
                Action::Check => "Check".into(),
                Action::Call => format!("Call {} bb", bb(next.bets()[actor] - n.bets()[actor])),
                Action::RaiseTo(x) => format!("Raise to {} bb", bb(x)),
            };
            let tile = Rect::from_min_size(at(156. + step * i as f32), vec2(r.width(), step - 8.));
            let hit = hit(ui, tile, ("follow", n.index(), i));
            ui.painter().rect_filled(tile, 10, WELL);
            let ink = action_color(&actions, a);
            outline(
                ui,
                tile,
                10,
                if hit.has_focus() {
                    TEXT
                } else if hit.hovered() {
                    ink
                } else {
                    LINE
                },
            );
            let pos = tile.left_center() - vec2(0., 6.);
            heading(ui, pos + vec2(13., 0.), &name, 16., ink);
            let values = rows.map(|row| row.strategy()[i]);
            let rates = [0, 1].map(|j| {
                if seen[j] == 0 {
                    "—".into()
                } else {
                    rate(values[j])
                }
            });
            let diff = if seen.contains(&0) {
                "—".into()
            } else {
                let delta = 100. * (values[1] - values[0]);
                if delta.abs() < 0.05 {
                    "0.0".into()
                } else {
                    format!("{delta:+.1}")
                }
            };
            for (j, v) in [&rates[0], &rates[1], &diff].into_iter().enumerate() {
                right(
                    ui,
                    pos + vec2(cols[j], 0.),
                    v,
                    16.,
                    if j == 2 { ink } else { TEXT },
                );
            }
            let bar = tile.shrink(13.).with_min_y(tile.bottom() - 17.);
            ui.painter().rect_filled(bar, 2, LINE);
            let k = usize::from(!original);
            if seen[k] > 0 && values[k] > 0. {
                ui.painter().rect_filled(
                    bar.with_max_x(bar.left() + values[k] as f32 * bar.width()),
                    2,
                    ink,
                );
            }
            hit.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!(
                        "{name}. Original {}. New {}. Change {diff} percentage points.",
                        rates[0], rates[1]
                    ),
                )
            });
            if hit.clicked() {
                self.path.push((actor, a));
                *focus = true;
                ui.ctx().request_discard("See the reply");
                break;
            }
        }
        step
    }
}

fn outcome(ui: &Ui, r: Rect, n: Node<'_>) {
    panel(ui, r);
    let b = r.shrink(24.);
    let mask = n.live_mask();
    let pot = bb(n.bets().iter().sum());
    let end = if mask.count_ones() == 1 {
        format!("{} wins the pot", FULL[mask.trailing_zeros() as usize])
    } else {
        "Showdown".into()
    };
    let caption = if mask.count_ones() == 1 {
        "Everyone else folded."
    } else {
        "Best hand wins on each board. Ties split the pot."
    };
    heading(ui, b.min + vec2(0., 21.), &end, 22., TEXT);
    right(
        ui,
        b.right_top() + vec2(0., 21.),
        format!("{pot} bb"),
        20.,
        MINT,
    );
    label(ui, b.min + vec2(0., 59.), caption, 16., MUTED);
    let mut spoken = format!("{end}. {pot} bb. {caption}");
    for (i, &x) in n.bets().iter().enumerate() {
        let row = rect(b.left(), b.top() + 96. + 56. * i as f32, b.width(), 48.);
        let a = mask & (1 << i) != 0;
        let status = if a { "In" } else { "Folded" };
        ui.painter().rect_filled(row, 8, WELL);
        heading(
            ui,
            row.left_center() + vec2(12., 0.),
            FULL[i],
            16.,
            if a { TEXT } else { MUTED },
        );
        label(ui, row.center(), status, 15., if a { MINT } else { MUTED });
        right(
            ui,
            row.right_center() - vec2(12., 0.),
            format!("{} bb", bb(x)),
            16.,
            TEXT,
        );
        spoken += &format!(" {}. {status}. {} bb in.", FULL[i], bb(x));
    }
    readout(ui, b, "final pot", || spoken.clone());
}
