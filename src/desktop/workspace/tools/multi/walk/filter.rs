use super::*;
use wsolver::three::physical::Cards;

#[derive(Clone, Default)]
pub(super) struct Draft {
    pub seat: usize,
    pub range: String,
}
#[derive(Clone)]
pub(super) struct Selection {
    pub draft: Draft,
    pub hands: Arc<[[Card; 2]]>,
}
impl Selection {
    pub fn label(&self) -> String {
        let text = self.draft.range.trim();
        let name = if text.chars().count() <= 14 {
            text.to_owned()
        } else {
            format!("{}…", text.chars().take(12).collect::<String>())
        };
        format!(
            "Seat {}  ·  {}  ·  {} {}",
            self.draft.seat + 1,
            name,
            self.hands.len(),
            if self.hands.len() == 1 {
                "hand"
            } else {
                "hands"
            }
        )
    }
}
pub(super) enum Exit {
    Apply(Selection),
    Clear,
    Cancel,
}

impl Draft {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        step: &Step,
        cards: &Cards,
        active: bool,
        all_in: bool,
    ) -> Option<Exit> {
        panel(ui, r);
        let w = (r.width() - 80.).min(740.);
        let x = r.center().x - w * 0.5;
        let y = r.center().y - 220.;
        let title = if all_in {
            "Which hands reached the all-in?"
        } else {
            "Which hands reached this line?"
        };
        heading(ui, pos2(x, y + 18.), title, 24., TEXT);
        if button(ui, rect(x + w - 107., y, 107., 39.), "Cancel", None) {
            return Some(Exit::Cancel);
        }
        let note = "Look back at the same bets with a hand or group in one seat. Other players keep their strategies. A folded hand still takes two cards out of the deck.";
        paragraph(ui, rect(x, y + 55., w - 12., 56.), note, MUTED);
        readout(ui, rect(x, y, w - 120., 109.), "about filter", || {
            format!("{title} {note}")
        });
        for i in 0..3 {
            let bounds = rect(x + i as f32 * 103., y + 119., 97., 40.);
            let label = format!("Seat {}", i + 1);
            let response = hit(ui, bounds, ("filter seat", i));
            if response.clicked() {
                self.seat = i;
                ui.ctx().request_discard("Select the seat with known cards");
            }
            let color = nav_tab(ui, &response, &label, self.seat == i);
            ui.painter().text(
                bounds.center(),
                Align2::CENTER_CENTER,
                label,
                bold(15.),
                color,
            );
        }
        for (i, &c) in step.board.iter().rev().enumerate() {
            card(
                ui,
                rect(x + w - 37. - 43. * i as f32, y + 109., 37., 52.),
                c,
            );
        }
        let title = format!("Hands for Seat {}", self.seat + 1);
        label(ui, pos2(x, y + 192.), &title, 15., TEXT);
        let field = rect(x, y + 211., w, 44.);
        fields::named_input(
            ui,
            field,
            "Hands to observe",
            &title,
            &mut self.range,
            false,
        );
        let seat = &cards.hands()[self.seat];
        let left = 52 - cards.start().len();
        let samples = if all_in
            && seat.len() == left * (left - 1) / 2
            && ["Kh", "Jd"]
                .iter()
                .all(|s| !step.board.contains(&parse_card(s).unwrap()))
        {
            vec![
                ("One hand  ·  KhJd".to_owned(), "KhJd".to_owned()),
                ("All offsuit KJ".into(), "KJo".into()),
                ("Aces and kings".into(), "AA,KK".into()),
            ]
        } else {
            seat.iter()
                .map(|h| h.cards)
                .filter(|[a, b]| !step.board.contains(a) && !step.board.contains(b))
                .take(3)
                .map(|[a, b]| {
                    let text = format!("{}{}", card_name(a), card_name(b));
                    (format!("One hand  ·  {text}"), text)
                })
                .collect()
        };
        for (i, (name, v)) in samples.into_iter().enumerate() {
            let a = rect(x + i as f32 * 160., y + 266., 152., 34.);
            if button(ui, a, &name, None) {
                self.range = v;
                ui.ctx().request_discard("Preview chosen hands");
            }
        }
        let matched = cards.matching_hands(self.seat, &step.board, self.range.trim());
        let (hint, color) = if self.range.trim().is_empty() {
            (
                "Enter a hand or choose an example. Separate hands with commas.".into(),
                MUTED,
            )
        } else {
            match &matched {
                Ok(v) => {
                    if v.len() == 1 {
                        combo(ui, rect(x + w - 73., y + 309., 70., 40.), v[0]);
                    }
                    (
                        format!(
                            "{} matching {}. Original range weights stay in use.",
                            v.len(),
                            if v.len() == 1 { "hand" } else { "hands" }
                        ),
                        MINT,
                    )
                }
                Err(e) => (e.clone(), CORAL),
            }
        };
        let msg = rect(x, y + 317., w - 84., 52.);
        paragraph(ui, msg, &hint, color);
        readout(ui, msg, "hand match", || {
            format!("Board {}. {hint}", card_names(&step.board))
        });
        if active && button(ui, rect(x, y + 389., 164., 44.), "Show all hands", None) {
            return Some(Exit::Clear);
        }
        if !self.range.trim().is_empty()
            && let Ok(hands) = matched
            && button(
                ui,
                rect(x + w - 168., y + 389., 168., 44.),
                if step.board.len() == 3 {
                    "Update turns"
                } else {
                    "Update rivers"
                },
                Some(MINT),
            )
        {
            return Some(Exit::Apply(Selection {
                draft: self.clone(),
                hands: hands.into(),
            }));
        }
        None
    }
}
