mod selection;
use super::*;
use selection::Selection;
use wsolver::three::physical::lock::Rule;

pub(super) struct Form {
    guided: bool,
    hand: Option<usize>,
    options: Vec<Selection>,
    scope: usize,
    rates: rates::Rates,
    error: Option<String>,
}

pub(super) enum Exit {
    Cancel,
    Review(Rule),
    Compare(Rule),
}

impl Form {
    pub fn new(node: Node<'_>, step: &Step, a: &Analysis, hand: Option<usize>) -> Self {
        Self::build(node, step, a, hand, false)
    }
    pub fn lesson(node: Node<'_>, step: &Step, a: &Analysis) -> Self {
        Self::build(node, step, a, None, true)
    }
    fn build(node: Node<'_>, step: &Step, a: &Analysis, hand: Option<usize>, guided: bool) -> Self {
        let names = node
            .choices()
            .map(|(a, ch)| decision::name(a, node, ch))
            .collect();
        Self {
            guided,
            hand,
            options: Selection::options(a, step, hand),
            scope: 0,
            rates: rates::Rates::new(
                names,
                node.choices()
                    .map(|(action, _)| (guided && action == Action::Fold).then_some(7500)),
            ),
            error: None,
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
        step: &Step,
        s: &Solution,
        a: &Analysis,
    ) -> Option<Exit> {
        let left = body.with_max_x(body.left() + body.width() * 0.43);
        let side = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, side);
        let l = left.shrink(19.);
        let p = side.shrink(20.);
        let (x, y) = (l.left(), l.top());
        let hand = self.hand.map(|i| &a.decision.hands[i]);
        let game = s.profile.game();
        let node = game.tree().node(step.id).unwrap();
        let title = format!("Lock moves for Seat {}", a.decision.seat + 1);
        heading(ui, pos2(x, y + 14.), &title, 22., TEXT);
        let w = 42.;
        let face = |i| rect(x + i as f32 * (w + 5.), y + 48., w, 58.);
        if let Some(h) = hand {
            for (i, c) in h.cards.into_iter().enumerate() {
                card(ui, face(i), c);
            }
        }
        let shift = if hand.is_some() { 116. } else { 0. };
        for (i, &c) in step.board.iter().enumerate() {
            card(ui, face(i).translate(vec2(shift, 0.)), c);
        }
        readout(ui, l.with_max_y(y + 108.), "lock holding", || {
            let cards = hand.map_or_else(|| "Range".into(), |h| card_names(&h.cards));
            format!("{title}. {cards}. Board {}.", card_names(&step.board))
        });
        crate::desktop::deal::fit(
            ui,
            rect(x, y + 115., l.width(), 30.),
            &step.label,
            15.,
            BLUE,
        );
        readout(ui, rect(x, y + 115., l.width(), 30.), "last move", || {
            step.label.clone()
        });
        if self.options.len() > 1 {
            let step = (l.width() + 6.) / self.options.len() as f32;
            for (i, opt) in self.options.iter().enumerate() {
                let b = rect(x + step * i as f32, y + 151., step - 6., 34.);
                let pick = keyed_button(
                    ui,
                    b,
                    &opt.title,
                    (i == self.scope).then_some(BLUE),
                    ("lock scope", i),
                );
                pick.widget_info(|| {
                    WidgetInfo::selected(
                        Role::RadioButton,
                        true,
                        i == self.scope,
                        format!(
                            "{}, {} {}",
                            opt.title,
                            opt.count,
                            if opt.count == 1 { "hand" } else { "hands" }
                        ),
                    )
                });
                if pick.clicked() {
                    self.scope = i;
                    self.error = None;
                    ui.ctx().request_discard("Change the lock selection");
                }
            }
        }
        if self.hand.is_none() {
            let rule = if self.guided {
                "Who gains when Seat 2 folds this often?"
            } else {
                "Each selected hand follows the rates you set."
            };
            let rr = rect(x, y + 151., l.width(), 34.);
            crate::desktop::deal::fit(ui, rr, rule, 15., TEXT);
            readout(ui, rr, "all hands", || rule.into());
        }
        let chosen = &self.options[self.scope];
        let n = chosen.count;
        let noun = if n == 1 { "hand" } else { "hands" };
        let skip = if chosen.skipped == 1 {
            "   ·   1 locked hand skipped".to_string()
        } else if chosen.skipped > 0 {
            format!("   ·   {} locked hands skipped", chosen.skipped)
        } else {
            String::new()
        };
        let amount = format!("{n} {noun} selected{skip}");
        let freq = if chosen.rates.is_some() {
            format!(
                "Before this lock   ·   {} of the range",
                frequency(chosen.mass)
            )
        } else {
            "This selection never reaches the decision".into()
        };
        let row = rect(x, y + 193., l.width(), 25.);
        crate::desktop::deal::fit(ui, row, &amount, 16., TEXT);
        crate::desktop::deal::fit(ui, row.translate(vec2(0., 26.)), &freq, 14., MUTED);
        readout(ui, rect(x, y + 193., l.width(), 51.), "lock counts", || {
            format!("{amount}. {freq}.")
        });
        let row_h = ((l.height() - 253.) / node.choices().len() as f32).min(56.);
        for (i, (action, child)) in node.choices().enumerate() {
            let row = rect(x, y + 251. + i as f32 * row_h, l.width(), row_h - 4.);
            ui.painter().rect_filled(row, 7, WELL);
            let name = decision::name(action, node, child);
            let rate = chosen
                .rates
                .as_ref()
                .map_or_else(|| "—".to_owned(), |mix| frequency(mix[i]));
            heading(ui, row.left_center() + vec2(12., 0.), &name, 15., TEXT);
            right(ui, row.right_center() - vec2(12., 0.), &rate, 15., MINT);
            readout(ui, row, ("before lock", i), || {
                format!("Before. {name} {rate}.")
            });
        }
        if let Some(e) = &self.error {
            paragraph(ui, l.with_min_y(y + 144.).with_max_y(y + 190.), e, CORAL);
        }
        let next = if self.guided {
            "Solve & compare"
        } else {
            "Review setup"
        };
        match self.rates.show(ui, p, next)? {
            rates::Finish::Cancel => Some(Exit::Cancel),
            rates::Finish::Use(shares) => {
                let cards = chosen.hands.clone();
                match Rule::at(game, step.id, &step.board, cards, &shares) {
                    Ok(rule) if self.guided => Some(Exit::Compare(rule)),
                    Ok(rule) => Some(Exit::Review(rule)),
                    Err(e) => {
                        self.error = Some(e);
                        None
                    }
                }
            }
        }
    }
}
