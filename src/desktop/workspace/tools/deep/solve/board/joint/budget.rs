use super::*;

fn mib(bytes: usize) -> String {
    format!("{:.1} MiB", bytes as f64 / 1048576.)
}

impl Info {
    pub(super) fn top(&self, ui: &Ui, area: Rect, reading: Option<&wsolver::table::turn::Reading>) {
        self.cards(ui, area, reading, self.river.label());
    }
    pub(super) fn cards(
        &self,
        ui: &Ui,
        area: Rect,
        reading: Option<&wsolver::table::turn::Reading>,
        later: &str,
    ) {
        let river = reading.and_then(|r| r.decision().card);
        let street = if river.is_some() { "River" } else { "Turn" };
        ui.painter().rect_filled(area, 14, rgb(16, 51, 52));
        let b = area.shrink(18.);
        let h = (b.height() - 28.).min(124.);
        let w = h * 0.72;
        let first = b.left();
        let last = b.right() - 2. * w - 8.;
        heading(
            ui,
            pos2(first, b.top() + 7.),
            street.to_uppercase(),
            13.,
            MINT,
        );
        heading(ui, pos2(last, b.top() + 7.), "EXAMPLE HAND", 13., MINT);
        let face = |x: f32| rect(x, b.top() + 26., w, h);
        for (i, &c) in self.board.iter().enumerate() {
            card(ui, face(first + i as f32 * (w + 8.)), c)
        }
        let hidden = face(first + 4. * (w + 8.));
        if let Some(c) = river {
            card(ui, hidden, c);
        } else {
            outline(ui, hidden, 8, MINT);
            ui.painter()
                .text(hidden.center(), Align2::CENTER_CENTER, "?", bold(26.), MINT);
        }
        for (i, &c) in self.hand.iter().enumerate() {
            card(ui, face(last + i as f32 * (w + 8.)), c)
        }
        let x = hidden.right() + 26.;
        let value = reading.map_or_else(|| amount(self.chips.pot), |r| r.pot().to_string());
        let pot = format!("{value} bb in play");
        let note = reading.map_or_else(
            || "The river is still hidden".to_string(),
            |r| format!("{} bb left to play", r.left()),
        );

        heading(ui, pos2(x, b.center().y - 29.), &pot, 23., TEXT);
        label(ui, pos2(x, b.center().y + 2.), &note, 16., MINT);
        label(ui, pos2(x, b.center().y + 31.), later, 15., TEXT);
        readout(ui, area, "both cards", || {
            let mut cards = self.board.to_vec();
            cards.extend(river);
            format!(
                "{street} {}. {note}. Your hand {}. {pot}. {later}.",
                card_names(&cards),
                card_names(&self.hand)
            )
        });
    }

    fn payments(&self, ui: &Ui, area: Rect) -> (bool, bool) {
        panel(ui, area);
        let b = area.shrink(21.);
        let y = |h| b.top() + h;
        let x = b.left();
        heading(ui, pos2(x, y(9.)), "Who acts first?", 18., TEXT);
        let mut speech = String::new();
        for i in 0..2 {
            let name = format!("{}   ·   {}", i + 1, self.seats[i]);
            let money = format!("{} bb left", amount(self.chips.left[i]));
            let paid = format!("Already paid {} bb", amount(self.chips.paid[i]));
            let top = y(52. + i as f32 * 61.);
            heading(
                ui,
                pos2(x, top),
                &name,
                16.,
                if i == 0 { MINT } else { TEXT },
            );
            right(ui, pos2(b.right(), top), &money, 16., TEXT);
            label(ui, pos2(x, top + 22.), &paid, 14., MUTED);
            speech += &format!("{name}. {money}. {paid}. ");
        }
        let dead = self.chips.pot - self.chips.paid.iter().sum::<u32>();
        let note = if self.folded == 0 {
            "Two players from the start".to_owned()
        } else {
            format!(
                "{} folded   ·   {} bb from folds",
                self.folded,
                amount(dead)
            )
        };
        label(ui, pos2(x, y(170.)), &note, 15., MUTED);
        let mut sizes = format!("Turn   ·   {}", self.menu);
        if let River::Custom(menu) = self.river {
            sizes += &format!("\nRiver   ·   {}", menu.summary(2));
        }
        paragraph(ui, b.with_min_y(y(199.)), &sizes, TEXT);
        readout(ui, area, "joint stacks", || {
            format!("{speech}{note}. {sizes}.")
        });
        let river = rect(b.right() - 120., b.top() - 7., 120., 33.);
        (
            button(ui, river.translate(vec2(-128., 0.)), "Turn bets", None),
            button(ui, river, "River bets", None),
        )
    }
}

impl Game {
    pub(super) fn bytes(&self) -> usize {
        self.prepared.cost().bytes() + self.reserved
    }
    pub(super) fn preview(&mut self, ui: &Ui, area: Rect, tuning: Tuning) -> bool {
        let top = area.with_max_y(area.top() + (area.height() * 0.32).clamp(142., 192.));
        self.info.top(ui, top, None);
        let body = area.with_min_y(top.bottom() + 14.);
        let (turn, edit) = self
            .info
            .payments(ui, body.with_max_x(body.center().x - 7.));
        let panel_rect = body.with_min_x(body.center().x + 7.);
        panel(ui, panel_rect);
        let b = panel_rect.shrink(21.);
        let cost = self.prepared.cost();
        let total = mib(self.bytes());
        let point = |h| pos2(b.left(), b.top() + h);
        heading(ui, point(9.), "Training memory", 18., TEXT);
        right(ui, pos2(b.right(), point(9.).y), &total, 17., MINT);
        let save = rect(b.left() + 157., b.top() - 7., 70., 33.);
        if button(ui, save, "Save", None) {
            let text = self.document(tuning).and_then(|d| d.to_json());
            self.save = Some(Box::new(local::Save::new(text)));
            self.receipt = None;
            ui.ctx().request_discard("Name the turn");
        }
        self.copy(ui, rect(save.right() + 8., save.top(), 105., 33.), tuning);
        let mut x = b.left();
        let mut speech = format!("Training memory {total}.");
        for (i, (name, bytes, tint)) in [
            ("River probabilities", cost.matrices, MINT),
            ("Showdown cache", cost.checkdown, rgb(195, 164, 248)),
            ("Calculations", cost.traversal, rgb(137, 176, 248)),
            ("Strategies", cost.strategies, GOLD),
            ("Previous result", self.reserved, rgb(249, 153, 152)),
        ]
        .into_iter()
        .filter(|(label, bytes, _)| {
            !matches!(*label, "Showdown cache" | "Previous result") || *bytes != 0
        })
        .enumerate()
        {
            let w = b.width() * bytes as f32 / self.bytes() as f32;
            if w > 0. {
                ui.painter()
                    .rect_filled(rect(x, point(39.).y, w, 9.), 0, tint);
            }
            x += w;
            let y = point(
                70. + match (cost.checkdown > 0, self.reserved > 0) {
                    (true, true) => 20.,
                    (false, false) => 32.,
                    _ => 25.,
                } * i as f32,
            )
            .y;
            ui.painter().circle_filled(pos2(b.left() + 5., y), 4., tint);
            label(ui, pos2(b.left() + 19., y), name, 15., TEXT);
            let value = mib(bytes);
            right(ui, pos2(b.right(), y), &value, 15., TEXT);
            speech += &format!(" {name} {value}.");
        }
        let detail = format!(
            "{} hands against {}   ·   48 possible rivers",
            cost.hands[0], cost.hands[1]
        );
        label(ui, point(176.), &detail, 15., TEXT);
        let note = match &self.receipt {
            Some(Ok(n)) => &format!(
                "Copied {n} bytes including the bets and your example hand. Open the setup to calculate the prices again."
            ),
            Some(Err(e)) => e.as_str(),
            None if self.reserved>0&&self.turn_error.is_none()=>"The original prices stay available until the new solve finishes. Only the turn and river are trained again.",
            None => self.turn_error.unwrap_or(
                "Earlier moves stay fixed. No rake. Allow extra memory for the app and hand rankings.",
            ),
        };
        paragraph(
            ui,
            b.with_min_y(point(203.).y),
            note,
            if self.turn_error.is_some() || matches!(self.receipt, Some(Err(_))) {
                CORAL
            } else {
                MUTED
            },
        );
        readout(ui, panel_rect, "joint memory", || {
            format!("{speech} {detail}. {note}")
        });
        let edit = edit || key(ui, Key::R);
        if turn || key(ui, Key::T) {
            self.receipt = None;
            self.turn_edit = Some(self.turn_sizes);
            self.turn_error = None;
            ui.ctx().request_discard("Choose turn bets");
        } else if edit {
            self.receipt = None;
            self.turn_error = None;
        }
        edit
    }
}
