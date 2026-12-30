use super::*;

pub(super) enum Choice {
    Keep,
    Use([Card; 2]),
}

#[derive(Default)]
pub(super) struct Picker {
    chosen: Vec<Card>,
}

impl Picker {
    pub(super) fn show(&mut self, ui: &Ui, body: Rect, gap: f32, board: &[Card]) -> Option<Choice> {
        let title = "Choose a hand for both boards";
        let note = "1,128 hands fit both boards. Pick two cards or try an example. The four community cards are shaded.";
        heading(ui, body.left_top() + vec2(0., 19.), title, 24., TEXT);
        label(ui, body.left_top() + vec2(0., 52.), note, 14., MUTED);
        readout(ui, body.with_max_y(body.top() + 70.), "picker", || {
            format!("{title}. {note}")
        });
        if button(
            ui,
            rect(body.right() - 146., body.top() + 14., 146., 38.),
            "Keep current",
            None,
        ) || escape(ui)
        {
            return Some(Choice::Keep);
        }
        let row = body.with_min_y(body.top() + 86.);
        let deck = row.with_max_x(row.right() - (row.width() * 0.30).clamp(296., 384.) - gap);
        let side = row.with_min_x(deck.right() + gap);
        panel(ui, deck);
        panel(ui, side);
        let r = deck.shrink(18.);
        heading(
            ui,
            r.left_top() + vec2(0., 13.),
            "Available cards",
            19.,
            TEXT,
        );
        let clear = rect(r.right() - 96., r.top(), 96., 31.);
        if !self.chosen.is_empty() && button(ui, clear, "Clear", None) {
            self.chosen.clear();
        }
        let grid = r.with_min_y(r.top() + 42.).with_max_y(r.bottom() - 46.);
        let w = (grid.width() / 13.).min(grid.height() / 4. * 0.74);
        let h = w / 0.74;
        let start = grid.center() - vec2(6.5 * w, 2. * h);
        for s in 0..4 {
            for k in 0..13 {
                let c = (12 - k) * 4 + 3 - s;
                let tile = rect(
                    start.x + k as f32 * w + 4.,
                    start.y + s as f32 * h + 4.,
                    w - 8.,
                    h - 10.,
                );
                card(ui, tile, c);
                if board.contains(&c) {
                    ui.painter()
                        .rect_filled(tile, 7, Color32::from_black_alpha(188));
                    continue;
                }
                let on = self.chosen.contains(&c);
                let pick = hit(ui, tile, ("common card", c));
                let name = format!("Pick {}", card_names(&[c]));
                pick.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, &name));
                ui.ctx()
                    .accesskit_node_builder(pick.id, |node| node.set_selected(on));
                if on {
                    ui.painter().rect_stroke(
                        tile.expand(2.),
                        8,
                        Stroke::new(3., MINT),
                        StrokeKind::Outside,
                    );
                }
                if pick.hovered() || pick.has_focus() {
                    outline(ui, tile.expand(3.), 8, GOLD);
                }
                if pick.clicked() {
                    if on {
                        self.chosen.retain(|v| *v != c);
                    } else {
                        if self.chosen.len() == 2 {
                            self.chosen.remove(0);
                        }
                        self.chosen.push(c);
                    }
                    ui.ctx().request_discard("Update selected cards");
                }
            }
        }
        let hint = "Pick again to remove a card. A third card replaces the first.";
        label(ui, r.left_bottom() - vec2(0., 16.), hint, 14., MUTED);
        readout(ui, r.with_min_y(r.bottom() - 36.), "how to select", || {
            hint.into()
        });
        let r = side.shrink(19.);
        heading(ui, r.left_top() + vec2(0., 14.), "Your hand", 19., TEXT);
        let examples = r.bottom() - 191.;
        let field = r.with_min_y(r.top() + 42.).with_max_y(examples - 92.);
        let height = field.height().min(121.);
        for i in 0..2 {
            let spot = rect(
                field.center().x + (i as f32 - 1.) * (height * 0.72 + 8.) + 4.,
                field.center().y - height * 0.5,
                height * 0.72,
                height,
            );
            if let Some(&c) = self.chosen.get(i) {
                card(ui, spot, c);
            } else {
                ui.painter().rect_filled(spot, 7, WELL);
                outline(ui, spot, 7, LINE);
                ui.painter()
                    .text(spot.center(), Align2::CENTER_CENTER, "?", bold(22.), MUTED);
            }
        }
        let selected = match self.chosen.as_slice() {
            [] => "Pick two cards",
            [_] => "Pick one more",
            _ => "Compare hand",
        };
        readout(ui, r.with_max_y(field.bottom()), "your hand", || {
            format!("Your hand. {}. {selected}.", card_names(&self.chosen))
        });
        let apply = rect(r.left(), examples - 69., r.width(), 42.);
        if let [a, b] = self.chosen.as_slice() {
            if button(ui, apply, selected, Some(MINT)) {
                return Some(Choice::Use([*a, *b]));
            }
        } else {
            ui.painter().rect_filled(apply, 8, WELL);
            ui.painter().text(
                apply.center(),
                Align2::CENTER_CENTER,
                selected,
                bold(15.),
                MUTED,
            );
        }
        heading(
            ui,
            pos2(r.left(), examples + 13.),
            "Try an example",
            17.,
            TEXT,
        );
        for (i, (name, hand)) in [
            ("King-jack", ["Kh", "Jd"]),
            ("Queen-jack", ["Qh", "Jh"]),
            ("Pocket aces", ["As", "Ah"]),
        ]
        .into_iter()
        .enumerate()
        {
            let hand = hand.map(|c| parse_card(c).unwrap());
            let b = rect(r.left(), examples + 33. + i as f32 * 55., r.width(), 47.);
            deal(ui, b.with_max_x(b.left() + 66.), &hand, 35.);
            let action = b.with_min_x(b.left() + 76.);
            if button(ui, action, name, None) {
                return Some(Choice::Use(hand));
            }
            readout(ui, b.with_max_x(action.left()), ("example", i), || {
                card_names(&hand)
            });
        }
        None
    }
}
