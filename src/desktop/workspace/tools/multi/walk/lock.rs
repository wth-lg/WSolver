use super::*;
use wsolver::three::physical::lock::Rule;

pub(super) struct Form {
    hand: usize,
    rates: rates::Rates,
    error: Option<String>,
}

pub(super) enum Exit {
    Cancel,
    Review(Rule),
}

impl Form {
    pub fn new(node: Node<'_>, hand: usize) -> Self {
        let names = node
            .choices()
            .map(|(a, ch)| decision::name(a, node, ch))
            .collect();
        Self {
            hand,
            rates: rates::Rates::new(names, node.choices().map(|_| None)),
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
        let h = &a.decision.hands[self.hand];
        let game = s.profile.game();
        let node = game.tree().node(step.id).unwrap();
        let title = format!("Lock moves for Seat {}", a.decision.seat + 1);
        heading(ui, pos2(x, y + 14.), &title, 22., TEXT);
        let w = 42.;
        let face = |i| rect(x + i as f32 * (w + 5.), y + 48., w, 58.);
        for (i, c) in h.cards.into_iter().enumerate() {
            card(ui, face(i), c);
        }
        for (i, &c) in step.board.iter().enumerate() {
            card(ui, face(i + 2).translate(vec2(22., 0.)), c);
        }
        readout(ui, l.with_max_y(y + 108.), "lock holding", || {
            format!(
                "{title}. {}. Board {}.",
                card_names(&h.cards),
                card_names(&step.board)
            )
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
        label(ui, pos2(x, y + 172.), "Before this lock", 15., MUTED);
        let row_h = ((l.height() - 285.) / h.policy.len() as f32).min(59.);
        for (i, (action, child)) in node.choices().enumerate() {
            let row = rect(x, y + 190. + i as f32 * row_h, l.width(), row_h - 4.);
            ui.painter().rect_filled(row, 7, WELL);
            let name = decision::name(action, node, child);
            let rate = frequency(h.policy[i]);
            heading(ui, row.left_center() + vec2(12., 0.), &name, 15., TEXT);
            right(ui, row.right_center() - vec2(12., 0.), &rate, 15., MINT);
            readout(ui, row, ("before lock", i), || {
                format!("Before. {name} {rate}.")
            });
        }
        let help = l.with_min_y(l.bottom() - 80.);
        let msg=self.error.as_deref().unwrap_or("Your lock applies to these two cards at this decision. Check the setup and solve again to see how all three players adjust.");
        paragraph(
            ui,
            help,
            msg,
            if self.error.is_some() { CORAL } else { MUTED },
        );
        readout(ui, help, "scope", || msg.to_owned());
        match self.rates.show(ui, p, "Review setup")? {
            rates::Finish::Cancel => Some(Exit::Cancel),
            rates::Finish::Use(shares) => {
                let cards = h.cards.map(card_name).concat();
                match Rule::at(game, step.id, &step.board, cards, &shares) {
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
