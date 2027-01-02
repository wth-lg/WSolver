use super::*;
use crate::desktop::paint::right;
use chop_solver::equity::combo_cards;
use wsolver::table::turn::Price;

pub(super) struct Set {
    group: Option<PracticeGroup>,
    hands: Vec<u16>,
    picks: Vec<usize>,
    index: usize,
    seed: u32,
}
impl Set {
    pub(super) fn start(r: &Reading, seed: u32, group: Option<PracticeGroup>) -> Option<Self> {
        Some(Self {
            hands: r
                .decision()
                .practice_matching(seed, |id| group.as_ref().is_none_or(|g| g.includes(id)))
                .ok()?,
            group,
            picks: vec![],
            index: 0,
            seed,
        })
    }
    pub(super) fn hand(&self) -> [u8; 2] {
        combo_cards(self.hands[self.index.min(self.hands.len() - 1)] as usize)
    }
    pub(super) fn show(&mut self, ui: &mut Ui, a: Rect, r: &Reading, gap: f64) -> bool {
        let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
        let foot = a.with_min_y(a.bottom() - 44.);
        let n = self.hands.len();
        let done = self.index == n;
        let state = if done {
            "Your results".into()
        } else {
            format!("Hand {} of {n}", self.index + 1)
        };
        heading(ui, row(0., 28.).left_center(), &state, 21., TEXT);
        let quality = format!("Local gap {gap:.3}%");
        right(
            ui,
            row(0., 28.).right_center(),
            &quality,
            14.,
            if gap > 1. { GOLD } else { MUTED },
        );
        if button(ui, foot, "Back to solution", None) || key(ui, Key::Escape) {
            return true;
        }
        let mut speech = format!("{state}. {quality}. ");
        if done {
            let mut total = 0.;
            for (i, (&id, &pick)) in self.hands.iter().zip(&self.picks).enumerate() {
                let v = r.hand(id).unwrap()[pick];
                let b = row(44. + 46. * i as f32, 42.);
                let pair = combo_cards(id as usize);
                combo(ui, b.with_max_x(a.left() + 79.).shrink(4.), pair);
                let name = prices::name(&v, false);
                label(ui, b.left_center() + vec2(94., 0.), &name, 15., TEXT);
                let loss = format!("{:.4} bb", v.loss);
                right(
                    ui,
                    b.right_center(),
                    &loss,
                    15.,
                    if v.loss < 0.00005 { MINT } else { TEXT },
                );
                total += v.loss;
                speech.push_str(&format!("{}. {name}. Loss {loss}. ", card_names(&pair)));
            }
            let score = format!("Average loss   {:.4} bb per move", total / n as f64);
            heading(ui, row(286., 29.).left_center(), &score, 17., TEXT);
            speech.push_str(&score);
            let again = foot.translate(vec2(0., -54.));
            if button(ui, again.with_max_x(a.center().x - 4.), "Try again", None) || key(ui, Key::R)
            {
                self.index = 0;
                self.picks.clear();
                ui.ctx().request_discard("Repeat hands");
            } else if (button(
                ui,
                again.with_min_x(a.center().x + 4.),
                "New set",
                Some(MINT),
            ) || key(ui, Key::N))
                && let Some(next) = Self::start(r, self.seed.wrapping_add(1), self.group.clone())
            {
                *self = next;
                ui.ctx().request_discard("Draw again");
            }
        } else {
            let values = r.hand(self.hands[self.index]).unwrap();
            if let Some(&idx) = self.picks.get(self.index) {
                let v = values[idx];
                let note = if v.loss < 0.00005 {
                    "Top value in this solve".into()
                } else {
                    format!("Another move gains {:.4} bb", v.loss)
                };
                heading(ui, row(52., 29.).left_center(), &note, 18., TEXT);
                speech.push_str(&note);
                for (i, m) in values.iter().enumerate() {
                    let step = (150. / values.len() as f32).min(63.);
                    let b = row(89. + i as f32 * step, step - 5.);
                    feedback(ui, b, m, i == idx, &mut speech);
                }
                let help = "You chose the outlined move. Each row shows how often this strategy plays it and the expected value from now. With a high gap, both can change.";
                paragraph(ui, row(245., 93.), help, MUTED);
                speech.push_str(help);
                let advance = if self.index + 1 == n {
                    "See results"
                } else {
                    "Next hand"
                };
                if button(ui, foot.translate(vec2(0., -54.)), advance, Some(MINT))
                    || key(ui, Key::N)
                {
                    self.index += 1;
                    ui.ctx().request_discard("Next flop hand");
                }
            } else {
                let prompt = self.group.as_ref().map_or_else(
                    || "How would you play this hand?".to_owned(),
                    |g| format!("{}   ·   Your move", g.name()),
                );
                heading(ui, row(54., 30.).left_center(), &prompt, 18., TEXT);
                speech.push_str(&prompt);
                speech.push(' ');
                for (i, v) in values.iter().enumerate() {
                    let name = format!("{}   {}", i + 1, prices::name(v, false));
                    let step = (169. / values.len() as f32).min(71.);
                    if button(ui, row(99. + i as f32 * step, step - 7.), &name, None)
                        || [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
                            .get(i)
                            .is_some_and(|&k| key(ui, k))
                    {
                        self.picks.push(i);
                        ui.ctx().request_discard("Reveal prices");
                        break;
                    }
                }
                let help = "Hands come from the player to act. Choose a move or press its number to reveal the strategy.";
                paragraph(ui, row(274., 98.), help, MUTED);
                speech.push_str(help);
            }
        }
        readout(ui, a, "flop practice", || speech.clone());
        false
    }
}
fn feedback(ui: &Ui, b: Rect, v: &Price, chosen: bool, note: &mut String) {
    ui.painter().rect_filled(b, 7, WELL);
    if chosen {
        outline(ui, b, 7, MINT);
    }
    let name = prices::name(v, false);
    let rate = format!("{:.2}%", v.frequency * 100.);
    let result = format!("{:+.4} bb", v.from_here);
    let c = b.shrink(11.);
    heading(ui, c.left_center(), &name, 16., TEXT);
    right(ui, c.center() + vec2(31., 0.), &rate, 15., MINT);
    right(ui, c.right_center(), &result, 15., TEXT);
    note.push_str(&format!(
        " {}{name}. Used {rate}. From now {result}. ",
        if chosen { "You chose " } else { "" }
    ));
}
