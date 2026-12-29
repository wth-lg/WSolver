use super::*;
use chop_solver::cards::{Card, parse_card};
use wsolver::table::Action;

const HANDS: [(&str, [&str; 2]); 3] = [
    ("Straight", ["Kh", "Jd"]),
    ("Ace high", ["As", "2d"]),
    ("Pair of queens", ["Qh", "Jh"]),
];

fn cards(i: usize) -> [Card; 2] {
    HANDS[i].1.map(|s| parse_card(s).expect("example card"))
}

#[derive(Default)]
pub(super) struct Challenge {
    guess: Option<usize>,
    answer: Option<[Answer; 3]>,
    summary: bool,
    last: usize,
}

#[derive(Clone, Copy)]
struct Answer {
    index: usize,
    rate: f64,
}

fn rates(s: &Solution) -> Option<[Answer; 3]> {
    let game = s.profile.game();
    let cols = game.columns(0, game.cards().start())?;
    let bet = game
        .tree()
        .root()
        .choices()
        .position(|(action, _)| action == Action::RaiseTo(300))?;
    let hand = |i| {
        let [a, b] = cards(i);
        let index = game.cards().hands()[cols.seat]
            .iter()
            .position(|h| h.cards == [a, b] || h.cards == [b, a])?;
        Some(Answer {
            index,
            rate: s.profile.policy()[cols.cell(index, bet)?],
        })
    };
    Some([hand(0)?, hand(1)?, hand(2)?])
}

impl Challenge {
    pub fn reveal(&mut self, s: &Solution) {
        if self.guess.is_some() {
            self.answer = rates(s);
        }
    }

    pub fn showing(&self) -> bool {
        self.answer.is_some() && !self.summary
    }

    pub fn toggle(&mut self, ui: &Ui, r: Rect) {
        if self.answer.is_some()
            && button(
                ui,
                r,
                if self.summary { "Your pick" } else { "Summary" },
                None,
            )
        {
            self.summary = !self.summary;
            ui.memory_mut(|m| m.request_focus(self.focus(ui)));
            ui.ctx().request_discard("Switch three-way result");
        }
    }

    pub fn focus(&self, ui: &Ui) -> Id {
        if self.showing() {
            ui.make_persistent_id(("answer", self.last))
        } else {
            ui.make_persistent_id("Explore hand")
        }
    }

    pub fn ask(&mut self, ui: &Ui, r: Rect) {
        let title = "Which hand bets 3 bb most?";
        let note = "Seat 1 can check, bet 3 big blinds into a pot of 11, or go all-in. Pick a hand, then choose Solve study. You can also solve without a guess.";
        heading(ui, r.left_top() + vec2(0., 16.), title, 22., TEXT);
        caption(ui, r, title, note);
        if let Some(i) = self.choices(ui, r) {
            self.guess = (self.guess != Some(i)).then_some(i);
            self.last = i;
            ui.ctx().request_discard("Pick a river hand");
        }
        let text = if self.guess.is_some() {
            "Change your mind? Pick another hand or select yours again to clear it."
        } else {
            "Focus on the small bet. A strong hand has more than one way to win a big pot."
        };
        hint(ui, r, text);
    }

    pub fn review(&mut self, ui: &Ui, r: Rect, solution: &Solution) -> Option<usize> {
        let rows = self.answer?;
        let pick = self.guess?;
        let high = highest(&rows);
        let title = if rows[pick].rate == high {
            if rows.iter().filter(|a| a.rate == high).count() > 1 {
                "Your pick tied for first"
            } else {
                "Your pick bets most often"
            }
        } else {
            "Compare your pick"
        };
        let note = "How often Seat 1 bets 3 bb with each hand. Select a hand to compare the value of checking, betting and going all-in.";
        heading(ui, r.left_top() + vec2(0., 16.), title, 22., TEXT);
        right(
            ui,
            r.right_top() + vec2(0., 16.),
            format!("Round {}", solution.kept.round),
            14.,
            MUTED,
        );
        caption(ui, r, title, note);
        hint(
            ui,
            r,
            "Even a straight can check and raise if someone bets. A pair can bet small hoping for a call from a weaker hand. Compare what each move earns.",
        );
        let footer = r.with_min_y(r.bottom() - 45.);
        let info = format!("Largest gain   {:.3}% of pot", solution.kept.worst_pct);
        label(ui, footer.left_center(), &info, 14., MUTED);
        readout(ui, footer, "prediction accuracy", || info.clone());
        if let Some(i) = self.choices(ui, r) {
            self.last = i;
            ui.ctx().request_discard("Explore prediction");
            return Some(rows[i].index);
        }
        None
    }

    fn choices(&self, ui: &Ui, r: Rect) -> Option<usize> {
        let gap = 12.;
        let w = (r.width() - gap * 2.) / 3.;
        let top = r.top() + 105.;
        let height = height(r);
        let best = self.answer.as_ref().map(highest);
        for (i, (name, _)) in HANDS.into_iter().enumerate() {
            let b = rect(r.left() + i as f32 * (w + gap), top, w, height);
            let answer = self.answer.map(|a| a[i]);
            let won = answer.is_some_and(|a| Some(a.rate) == best);
            let picked = self.guess == Some(i);
            let review = answer.is_some();
            let select = hit(ui, b, (if review { "answer" } else { "guess" }, i));
            let rate = answer.map(|a| walk::frequency(a.rate));
            let desc = match &rate {
                Some(f) => format!(
                    "{}. Bets 3 bb {}.{}{}",
                    card_names(&cards(i)),
                    f,
                    if won { " Most often." } else { "" },
                    if picked { " Your pick." } else { "" }
                ),
                None => card_names(&cards(i)),
            };
            select.widget_info(|| {
                if review {
                    WidgetInfo::labeled(Role::Button, true, format!("Inspect {name}"))
                } else {
                    WidgetInfo::selected(Role::RadioButton, true, picked, format!("Pick {name}"))
                }
            });
            ui.ctx().accesskit_node_builder(select.id, |n| {
                n.set_description(desc);
                if !review {
                    n.set_selected(picked);
                }
            });
            let (fill, accent) = if won {
                (rgb(22, 60, 57), MINT)
            } else if picked {
                (rgb(33, 53, 86), BLUE)
            } else if select.hovered() {
                (rgb(34, 44, 61), TEXT)
            } else {
                (WELL, MUTED)
            };
            let p = ui.painter();
            p.rect_filled(b, 13, fill);
            outline(
                ui,
                b,
                13,
                if won || picked || select.hovered() {
                    accent
                } else {
                    LINE
                },
            );
            if select.has_focus() {
                outline(ui, b.shrink(3.), 11, TEXT);
            }
            let mid = b.center().x;
            let center = |y: f32, text: &str, size, col| {
                p.text(pos2(mid, y), Align2::CENTER_CENTER, text, bold(size), col);
            };
            let status = match (review, picked, won) {
                (true, true, true) => "Your pick  ·  Most often",
                (_, true, _) => "Your pick",
                (_, _, true) => "Most often",
                (true, _, _) => "See values",
                _ => "Pick this hand",
            };
            let h = ((height - 103.) * 0.87)
                .clamp(55., 101.)
                .min((w - 34.) / 1.48);
            let y = b.top() + 15. + (height - h - 101.) * 0.5;
            for (j, card_id) in cards(i).into_iter().enumerate() {
                let x = mid + if j == 0 { -h * 0.72 - 3. } else { 3. };
                card(ui, rect(x, y, h * 0.72, h), card_id);
            }
            center(y + h + 22., name, 16., TEXT);
            if let (Some(f), Some(a)) = (rate, answer) {
                center(b.bottom() - 49., &f, 20., accent);
                let bar = b
                    .shrink(15.)
                    .with_min_y(b.bottom() - 34.)
                    .with_max_y(b.bottom() - 31.);
                p.rect_filled(bar, 2, LINE);
                p.rect_filled(
                    bar.with_max_x(bar.left() + bar.width() * a.rate as f32),
                    2,
                    accent,
                );
            }
            center(b.bottom() - 17., status, 13., accent);
            if select.clicked() {
                return Some(i);
            }
        }
        None
    }
}

fn highest(rows: &[Answer; 3]) -> f64 {
    rows.iter().map(|r| r.rate).fold(0., f64::max)
}

fn height(r: Rect) -> f32 {
    (r.height() - 266.).clamp(181., 282.)
}

fn hint(ui: &Ui, r: Rect, text: &str) {
    let area = r
        .with_min_y(r.top() + 125. + height(r))
        .with_max_y(r.bottom() - 64.);
    paragraph(ui, area, text, MUTED);
    readout(ui, area, "prediction hint", || text.into());
}

fn caption(ui: &Ui, r: Rect, title: &str, text: &str) {
    let area = r.with_min_y(r.top() + 48.).with_max_y(r.top() + 100.);
    paragraph(ui, area, text, MUTED);
    readout(ui, r.with_max_y(area.bottom()), "prediction", || {
        format!("{title}\n{text}")
    });
}
