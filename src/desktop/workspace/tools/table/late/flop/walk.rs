use super::*;

impl Play {
    pub(super) fn priced(
        policy: &Profile,
        node: usize,
        seat: usize,
        cards: Arc<Runouts>,
        flag: &AtomicBool,
    ) -> Result<Self, String> {
        let line = policy.flop_line(node, seat, &cards)?;
        let price = line.price(4, flag)?.ok_or("Stopped.")?;
        Ok(Self {
            seat,
            node,
            prior: line.prefix_fallback(),
            own: line.own_reach(),
            cards,
            price,
            chosen: None,
        })
    }

    pub(super) fn trace(&self, policy: &Profile) -> Option<String> {
        let n = policy.tree().node(self.node)?;
        let i = self.chosen?;
        let (a, _) = n.choices().nth(i)?;
        let name = SHORT[n.actor()? - 3];
        Some(format!("{name} {}", caption(a, n).0.to_lowercase()))
    }

    pub(super) fn finish(&self, ui: &Ui, r: Rect, n: Node, i: usize) -> bool {
        let net = self.price.moves[i].after.unwrap().ticks;
        let paid = n.committed()[self.seat] as f64;
        let lost = n.live_mask() & (1 << self.seat) == 0;
        let won = n.live_mask().count_ones() == 1 && !lost;
        let (title, why) = if lost {
            (
                "You folded",
                "Your net is fixed. Chips you already put in stay in the pot.",
            )
        } else if won {
            (
                "You won the pot",
                "Everyone else folded. Your uncalled bet comes back to you.",
            )
        } else {
            (
                "Through to showdown",
                "Turn and river check through. This averages every runout and opposing hand that could reach this point.",
            )
        };
        heading(ui, r.min + vec2(0., 16.), title, 23., TEXT);
        paragraph(ui, r.with_min_y(r.top() + 50.), why, MUTED);
        let mut say = format!("{title}. {why} ");
        for (j, (key, value)) in [
            ("Your chips in", format!("{} bb", paid / 4.)),
            (
                if lost || won {
                    "Chips back"
                } else {
                    "Average chips back"
                },
                format!("{:.3} bb", (paid + net).max(0.) / 4.),
            ),
            (
                if lost || won {
                    "Your net"
                } else {
                    "Your average net"
                },
                format!("{} bb", signed(net)),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(r.left(), r.top() + 117. + j as f32 * 56., r.width(), 50.);
            ui.painter().rect_filled(b, 8, WELL);
            let col = if j != 2 {
                TEXT
            } else if net < 0. {
                GOLD
            } else {
                MINT
            };
            heading(ui, b.left_center() + vec2(14., 0.), key, 16., col);
            right(ui, b.right_center() - vec2(14., 0.), &value, 18., col);
            say += &format!("{key} {value}. ");
        }
        let note = if lost || won {
            "Net counts all bets and blinds you paid, including earlier streets."
        } else if self.prior > 0. || self.price.actor_fallback > 0. {
            "Some moves leading here lacked training data. Treat this average as exploratory."
        } else {
            "This is the value of the final move from your seat. An individual deal can pay differently."
        };
        paragraph(ui, r.with_min_y(r.top() + 302.), note, MUTED);
        readout(ui, r, "flop result", || format!("{say} {note}"));
        button(
            ui,
            rect(r.left(), r.bottom() - 55., r.width(), 50.),
            "Replay this flop",
            Some(MINT),
        )
    }
}

impl Study {
    pub(super) fn back_flop(&mut self, first: bool) {
        if !first
            && let Screen::Ready(v) = &mut self.flop
            && v.chosen.take().is_some()
        {
            return;
        }
        if !self.past.is_empty() {
            if first {
                self.past.truncate(1);
            }
            let mut view = self.past.pop().unwrap();
            view.chosen = None;
            self.flop = Screen::Ready(Box::new(view));
        }
    }

    pub(super) fn follow(&mut self, index: usize) {
        let Screen::Ready(v) = &mut self.flop else {
            return;
        };
        v.chosen = Some(index);
        let child = self
            .policy
            .tree()
            .node(v.node)
            .unwrap()
            .choices()
            .nth(index)
            .unwrap()
            .1;
        if child.actor().is_none() || child.live_mask() & (1 << v.seat) == 0 {
            return;
        }
        let node = child.index();
        let seat = v.seat;
        let cards = v.cards.clone();
        let policy = self.policy.clone();
        let next = Screen::launch(move |flag| Play::priced(&policy, node, seat, cards, flag));
        if let Screen::Ready(prev) = std::mem::replace(&mut self.flop, next) {
            self.past.push(*prev);
        }
    }
}

pub(super) fn caption(a: Action, n: Node) -> (String, Color32) {
    match a {
        Action::Check => ("Check".into(), MINT),
        Action::RaiseTo(v) => (format!("Bet {} bb", v as f64 / 4.), GOLD),
        Action::Fold => ("Fold".into(), BLUE),
        Action::Call => {
            let cost = n.bets().iter().max().unwrap() - n.bets()[n.actor().unwrap()];
            (format!("Call {} bb", cost as f64 / 4.), MINT)
        }
    }
}

pub(super) fn action_key(ui: &Ui, i: usize) -> bool {
    let shortcut = [Key::Num1, Key::Num2][i];
    can_focus(ui)
        && ui.input(|input| {
            input.events.iter().any(|event| {
                matches!(event, Event::Key {
                key, pressed: true, repeat: false,
                modifiers: Modifiers::NONE, ..
            } if *key == shortcut)
            })
        })
}
