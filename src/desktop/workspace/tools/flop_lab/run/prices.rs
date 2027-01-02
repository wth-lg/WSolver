use super::*;
use crate::desktop::paint::right;
use wsolver::table::{Action, turn::Price};

pub(super) struct View {
    pub(super) range: bool,
    net: bool,
    hand: Option<u16>,
    back: &'static str,
}
pub(super) fn name(v: &Price, call: bool) -> String {
    match v.action {
        Action::Check => "Check".into(),
        Action::Call => format!("Call {} bb", v.add),
        Action::Fold => "Fold".into(),
        Action::RaiseTo(_) if call => format!("Raise to {} bb", v.add),
        Action::RaiseTo(_) => format!("Bet {} bb", v.add),
    }
}
impl View {
    pub(super) fn new(hand: Option<[u8; 2]>, back: &'static str) -> Self {
        Self {
            range: hand.is_none(),
            net: false,
            hand: hand.map(|[x, y]| combo_index(x, y) as u16),
            back,
        }
    }
    pub(super) fn show(&mut self, ui: &mut Ui, a: Rect, r: &Reading, gap: f64) -> bool {
        let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
        heading(ui, row(0., 28.).left_center(), "Compare moves", 21., TEXT);
        let mut summary = format!("Local gap {gap:.3}%");
        right(
            ui,
            row(0., 28.).right_center(),
            &summary,
            15.,
            if gap > 1. { GOLD } else { MUTED },
        );
        let pair = |y: f32| {
            let b = row(y, 36.);
            [
                b.with_max_x(b.center().x - 4.),
                b.with_min_x(b.center().x + 4.),
            ]
        };
        for (y, names, keys, choice) in [
            (
                45.,
                ["This hand", "Whole range"],
                [Key::H, Key::R],
                &mut self.range,
            ),
            (
                90.,
                ["From now", "Net result"],
                [Key::F, Key::N],
                &mut self.net,
            ),
        ] {
            if keys[0] == Key::H && self.hand.is_none() {
                let text = "Whole range   ·   Browse hands to pick a hand";
                label(ui, row(y, 36.).left_center(), text, 15., MINT);
                summary.push_str(&format!(". {text}"));
                continue;
            }
            for (i, b) in pair(y).into_iter().enumerate() {
                let chosen = *choice == (i == 1);
                if button(ui, b, names[i], chosen.then_some(MINT)) || key(ui, keys[i]) {
                    *choice = i == 1;
                    ui.ctx().request_discard("Change prices");
                }
            }
        }
        let read = if self.range {
            r.range()
        } else {
            self.hand.and_then(|id| r.hand(id))
        };
        let paid = r.paid();
        let caption = if self.net {
            format!("Net includes the {paid} bb already paid.")
        } else {
            format!("From now leaves out the {paid} bb already paid.")
        };
        summary.push_str(&format!(". {caption} "));
        label(ui, row(141., 22.).left_center(), &caption, 14., MUTED);
        if let Some(values) = read {
            let w = a.width();
            let head = row(164., 22.);
            let x = |f: f32| a.left() + f * w;
            label(ui, head.left_center() + vec2(10., 0.), "Move", 14., MUTED);
            let result = if self.net { "Net" } else { "From now" };
            for (q, t) in [(0.5, "Used"), (0.75, result), (0.975, "Loss")] {
                right(ui, pos2(x(q), head.center().y), t, 14., MUTED);
            }
            let faces = values.iter().any(|v| v.action == Action::Call);
            for (i, v) in values.iter().enumerate() {
                let step = ((a.height() - 333.) / values.len() as f32).min(46.);
                let area = row(189. + i as f32 * step, step - 4.);
                let val = if self.net { v.net } else { v.from_here };
                let name = name(v, faces);
                let tones = match v.action {
                    Action::Fold => BLUE,
                    Action::RaiseTo(_) => GOLD,
                    _ => MINT,
                };
                let pct = format!("{:.2}%", 100. * v.frequency);
                let gain = format!("{val:+.4}");
                let lost = format!("{:.4}", v.loss);
                ui.painter().rect_filled(area, 6, WELL);
                let at = |f: f32| pos2(x(f), area.center().y);
                heading(ui, area.left_center() + vec2(10., 0.), &name, 15., tones);
                right(ui, at(0.5), &pct, 15., TEXT);
                right(ui, at(0.75), &gain, 15., TEXT);
                right(
                    ui,
                    at(0.975),
                    &lost,
                    15.,
                    if v.loss > 0.00005 { CORAL } else { MUTED },
                );
                summary.push_str(&format!(
                    "{name}. Used {pct}. {result} {gain} bb. Loss {lost} bb. "
                ));
            }
        } else {
            paragraph(ui, row(191., 88.), "No reached hands to price here.", MUTED);
        }
        let help = if self.range {
            "Used shows how often the range chooses each move. Loss compares giving everyone the same move with the best single move for the range, in bb."
        } else {
            "Used shows how often this hand takes each move. Loss is the difference in bb from its highest priced move. A large local gap makes the prices less reliable."
        };
        paragraph(
            ui,
            a.with_min_y(a.bottom() - 140.).with_max_y(a.bottom() - 50.),
            help,
            MUTED,
        );
        readout(ui, a, "flop prices", || format!("{summary}{help}"));
        button(ui, a.with_min_y(a.bottom() - 44.), self.back, None) || key(ui, Key::Escape)
    }
}
