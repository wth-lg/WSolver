use super::{Lesson, Spot, Visit};
use crate::desktop::paint::*;
use eframe::egui::*;

// Give the same visible copy to keyboard and screen-reader users.
fn line(ui: &Ui, at: Pos2, text: impl ToString, size: f32, color: Color32) {
    let font = if size >= 17. {
        bold(size)
    } else {
        FontId::proportional(size)
    };
    let text = text.to_string();
    let r = ui
        .painter()
        .text(at, Align2::LEFT_CENTER, &text, font, color);
    readout(ui, r, ("rare", at.x as i32, at.y as i32), || text.clone());
}

fn rate(p: f64) -> String {
    if p > 0. && p < 0.000001 {
        format!("{:.3e}%", p * 100.)
    } else if p < 1. && p > 0.999999 {
        ">99.9999%".into()
    } else {
        format!("{:.4}%", p * 100.)
    }
}

impl Visit {
    pub(super) fn view(&mut self, ui: &Ui, area: Rect, gap: f32, lesson: &Lesson, ready: bool) {
        let left = area.with_max_x(area.left() + area.width() * 0.424);
        let right = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let spot = &lesson.boards[usize::from(self.other)];
        let a = left.shrink(20.);
        let b = right.shrink(22.);
        let at = |y| a.min + vec2(0., y);
        line(ui, at(12.), "You  ·  Big blind", 20., TEXT);
        line(
            ui,
            a.right_top() + vec2(-94., 12.),
            format!("Pot  {} bb", lesson.pot),
            19.,
            MINT,
        );
        let h = (a.height() * 0.17).min(100.);
        let felt = rect(a.left(), a.top() + 39., a.width(), h + 34.);
        ui.painter().rect_filled(felt, 12, rgb(18, 57, 58));
        let stride = (a.width() / 5.9).min(h * 0.84);
        for (i, c) in lesson.nines.iter().chain(&spot.flop).enumerate() {
            let x = felt.center().x + stride * (i as f32 - 2. + if i < 2 { -0.24 } else { 0.24 });
            card(
                ui,
                Rect::from_center_size(pos2(x, felt.center().y), vec2(stride * 0.86, h)),
                *c,
            );
        }
        readout(ui, felt, "rare cards", || {
            format!(
                "You hold {}. Flop {}.",
                card_names(&lesson.nines),
                card_names(&spot.flop)
            )
        });
        let y = felt.bottom() + 26.;
        line(
            ui,
            pos2(a.left(), y),
            "Blinds 0.5 / 1 bb   ·   Button adds 0.5 bb. You check.",
            15.,
            TEXT,
        );
        line(
            ui,
            pos2(a.left(), y + 26.),
            "Flop   ·   You check. The button bets 1 bb.",
            16.,
            TEXT,
        );
        let r = a.with_min_y(y + 61.);
        if let Some(answer) = self.answer {
            lesson.trace(ui, r, spot);
            spot.review(ui, b, lesson.gap, answer, self.other);
            let footer = b.with_min_y(b.bottom() - 38.);
            let compare = if self.other {
                "Return to 2c 7d 9h"
            } else {
                "Compare As 7d 6s"
            };
            self.focus_on(ui, compare);
            if button(ui, footer.with_max_x(b.left() + 191.), compare, Some(BLUE)) {
                self.other = !self.other;
                self.focus = true;
                ui.ctx().request_discard("Compare flop");
            } else if button(ui, footer.with_min_x(b.right() - 141.), "Try again", None) {
                self.answer = None;
                self.other = false;
                self.focus = true;
                ui.ctx().request_discard("Retry nines");
            }
        } else {
            let p = |y| r.min + vec2(0., y);
            line(ui, p(16.), "Full deck, two betting flops", 18., BLUE);
            let rules = "Only 2c 7d 9h and As 7d 6s allow a single\n1 bb bet. All other flops check through.";
            line(ui, p(66.), rules, 16., TEXT);
            let tails = "The turn and river run out for free when\nboth players stay in.";
            line(ui, p(128.), tails, 16., MUTED);
            let note = "A separate game from the five selected paths.";
            line(ui, r.left_bottom() - vec2(0., 12.), note, 14., MUTED);
            self.question(ui, b, lesson, ready);
        }
    }

    fn focus_on(&mut self, ui: &Ui, label: &str) {
        if self.focus && ui.is_enabled() && ui.memory(|m| m.allows_interaction(ui.layer_id())) {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(label)));
            self.focus = false;
        }
    }

    fn question(&mut self, ui: &Ui, r: Rect, lesson: &Lesson, ready: bool) {
        let p = |y| r.min + vec2(0., y);
        line(ui, p(11.), "Chosen example   ·   Your decision", 15., BLUE);
        let question = "Would you call with three nines?";
        line(ui, p(58.), question, 27., TEXT);
        let tell = "You checked twice. Now the button bets.";
        line(ui, p(113.), tell, 18., TEXT);
        let price = format!(
            "Pay {} bb to play for {} bb, or fold and give up the pot.",
            lesson.call,
            lesson.pot + lesson.call
        );
        line(ui, p(144.), price, 16., MUTED);
        let w = (r.width() - 14.) / 2.;
        let y = r.top() + r.height() * 0.48;
        let moves = [("1   Fold", Key::Num1), ("2   Call 1 bb", Key::Num2)];
        self.focus_on(ui, moves[0].0);
        for (i, (name, k)) in moves.into_iter().enumerate() {
            let rect = rect(r.left() + i as f32 * (w + 14.), y, w, 58.);
            let clicked = button(ui, rect, name, None);
            if ready && (clicked || ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))) {
                self.answer = Some(i);
                self.focus = true;
                ui.ctx().request_discard("Explain the bet");
                return;
            }
        }
        let hint = "Choose a move or press 1 or 2. No score is saved.";
        line(ui, pos2(r.left(), y + 95.), hint, 15., MUTED);
        let bottom = r.left_bottom() - vec2(0., 13.);
        line(ui, bottom - vec2(0., 32.), "Why this hand?", 18., GOLD);
        let why = "A small overall gap can hide a costly decision on one flop.";
        line(ui, bottom, why, 16., TEXT);
    }
}

impl Lesson {
    fn trace(&self, ui: &Ui, r: Rect, s: &Spot) {
        let p = |x, y| r.min + vec2(x, y);
        line(ui, p(0., 10.), "How the line plays", 18., BLUE);
        let c = r.width() * 0.32;
        let d = r.width() * 0.66;
        for (x, text) in [(0., "Button"), (c, "Call 0.5 bb"), (d, "Bet vs check")] {
            line(ui, p(x, 43.), text, 14., MUTED);
        }
        for (i, hand) in ["As Ad", "Kc Kd"].iter().enumerate() {
            let y = 71. + i as f32 * 27.;
            let bet = s.bet[i].map_or_else(|| "Blocked".into(), rate);
            line(ui, p(0., y), hand, 15., TEXT);
            line(ui, p(c, y), rate(self.limp[i]), 15., TEXT);
            line(ui, p(d, y), bet, 15., TEXT);
        }
        let chance = format!(
            "Flop chance with nines after the call   ·   {:.5}%",
            s.chance * 100.
        );
        let checks = format!(
            "Big blind checks this flop with nines   ·   {}",
            rate(s.check)
        );
        line(ui, p(0., 136.), chance, 15., MUTED);
        line(ui, p(0., 160.), checks, 15., MUTED);
        let weights = "Starting weights   ·   Button AsAd 2, KcKd 1\nBig blind AsQc 3, 9s9d 2   ·   Overlaps excluded";
        line(ui, r.left_bottom() - vec2(0., 22.), weights, 14., BLUE);
    }
}

impl Spot {
    fn review(&self, ui: &Ui, r: Rect, gap: f64, answer: usize, other: bool) {
        let at = |x, y| r.min + vec2(x, y);
        let best = usize::from(self.net[1] > self.net[0]);
        let names = ["Fold", "Call 1 bb"];
        // On the ace-high flop the mix is almost pure. Subtracting its
        // value from the better move loses precision in the per-deal gain.
        let other_move = 1 - best;
        let delta = self.frequency[other_move] * (self.net[best] - self.net[other_move]);
        let local = if delta < 0.00001 {
            format!("+{delta:.4e} bb")
        } else {
            format!("+{delta:.6} bb")
        };
        let title = if other {
            "Same line on the ace-high flop".to_string()
        } else {
            format!("You chose {}", names[answer])
        };
        line(ui, at(0., 11.), title, 20., TEXT);
        let col = r.width() * 0.245;
        let price = r.width() * 0.5;
        for (x, txt) in [
            (0., "Move"),
            (col, "Frequency"),
            (price, "Net bb from before blinds"),
        ] {
            line(ui, at(x, 45.), txt, 15., MUTED);
        }
        for (i, name) in names.iter().enumerate() {
            let y = 78. + i as f32 * 33.;
            let color = if i == best { MINT } else { TEXT };
            line(ui, at(0., y), name, 17., color);
            line(ui, at(col, y), rate(self.frequency[i]), 16., color);
            let net = format!("{:+.6}", self.net[i]);
            line(ui, at(price, y), net, 17., color);
            if i == best {
                line(ui, at(r.width() - 49., y), "Best", 16., MINT);
            }
        }
        let mix = format!("Current mix   ≈   {:+.6} bb", self.mix);
        line(ui, at(0., 146.), mix, 16., TEXT);
        let extra = (r.height() - 460.).max(0.);
        let band = rect(r.left(), r.top() + 170. + extra * 0.23, r.width(), 76.);
        ui.painter().rect_filled(band, 9, WELL);
        let cell = |x, y| band.min + vec2(x, y);
        let x = r.width() * 0.52;
        line(ui, cell(14., 22.), "Best move vs mix", 15., MUTED);
        line(ui, cell(14., 53.), local, 21., MINT);
        line(ui, cell(x, 22.), "Whole game mean gain", 15., MUTED);
        line(ui, cell(x, 53.), format!("{gap:.5e} bb"), 21., GOLD);

        let odds = if self.reach < 1e-12 {
            format!("{:.1} trillion", 1e-12 / self.reach)
        } else {
            format!("{:.0}", 1. / self.reach)
        };
        let story = format!(
            "This spot   ·   About 1 in {odds} deals   ·   {:.5e}",
            self.reach
        );
        let y = 273. + extra * 0.48;
        line(ui, at(0., y), story, 18., TEXT);
        let why = if self.bet[0].is_none() {
            "The ace blocks AsAd. Your nines trail the only hand left, KcKd."
        } else {
            "Your set beats both pairs. Nines almost always bet first."
        };
        line(ui, at(0., y + 27.), why, 16., TEXT);
        let effect = format!(
            "Always choosing {} here adds {:.5e} bb per deal.",
            names[best],
            delta * self.reach
        );
        line(ui, at(0., y + 51.), effect, 16., TEXT);
        let mean = "The overall gap averages what each player could gain by\nchanging their whole strategy. Adding local gains won’t give it.";
        line(ui, r.left_bottom() - vec2(0., 87.), mean, 15., MUTED);
    }
}
