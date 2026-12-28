use super::*;

impl Report {
    pub(super) fn show(&mut self, ui: &mut Ui, r: Rect, gap: f32, price: Price) {
        let top = r.with_max_y(r.top() + (r.height() * 0.35).min(252.));
        let mut body = r.with_min_y(top.bottom() + gap);
        let total = if self.detail.is_some() {
            self.list
                .hits
                .as_ref()
                .map_or(self.chart.rows.len(), Vec::len)
        } else if self.chart.rows.len() > 1 {
            let width = (r.width() * 0.38).clamp(292., 366.);
            let table = body.with_min_x(body.right() - width);
            body.max.x = table.left() - gap;
            self.hands(ui, table, price)
        } else {
            1
        };
        panel(ui, top);
        panel(ui, body);
        let a = top.shrink(20.);
        let (x, y) = (a.left(), a.top());
        heading(ui, pos2(x, y + 13.), "Omaha  ·  River call", 20., TEXT);
        if total == 0 {
            label(ui, pos2(x, y + 54.), "Board", 14., MUTED);
            for (i, &c) in self.chart.board.iter().enumerate() {
                card(ui, rect(x + i as f32 * 72., y + 72., 66., 90.), c);
            }
            heading(ui, pos2(x + 386., y + 94.), "No matching hand", 21., GOLD);
            readout(ui, top, "filter board", || {
                format!("Board {}. No matching hand.", card_names(&self.chart.board))
            });
            paragraph(
                ui,
                body.shrink(20.),
                "Search only your own four cards. A card on the board cannot be in your hand. Clear the search to see the full list.",
                MUTED,
            );
            return;
        }
        let title = if self.detail.is_some() {
            "Back to price"
        } else {
            "Why this price?"
        };
        if button(ui, rect(x + 196., y - 3., 127., 32.), title, None) {
            self.detail = if self.detail.is_some() {
                self.list.reveal = true;
                None
            } else {
                let i = self.list.row(self.selected);
                self.chart.detail(i).map(|d| (i, d))
            };
            ui.ctx().request_discard("Switch call explanation");
            return;
        }
        let before = self.selected;
        if total > 1 {
            right(
                ui,
                pos2(a.right() - 209., y + 13.),
                format!("{} of {total}", self.selected + 1),
                14.,
                MUTED,
            );
            if button(
                ui,
                rect(a.right() - 196., y - 3., 100., 32.),
                "Previous",
                None,
            ) {
                self.selected = (self.selected + total - 1) % total;
            }
            if button(
                ui,
                rect(a.right() - 86., y - 3., 86., 32.),
                "Next hand",
                None,
            ) {
                self.selected = (self.selected + 1) % total;
            }
        }
        if self.selected != before {
            self.list.reveal = true;
            ui.ctx().request_discard("Scroll to current hand");
        }
        let index = self.list.row(self.selected);
        let row = &self.chart.rows[index];
        let board = self.chart.board;
        let cards = row.hand.cards;
        let step = ((a.width() - 40.) / 9.).min((a.height() - 70.) * 0.73);
        let h = (step - 6.) * 1.38;
        let draw = |x: f32, title: &str, group: &[u8]| {
            label(ui, pos2(x, y + 56.), title, 14., MUTED);
            for (i, &c) in group.iter().enumerate() {
                card(ui, rect(x + i as f32 * step, y + 74., step - 6., h), c);
            }
        };
        draw(x, "Board", &board);
        draw(a.right() - 4. * step + 6., "Your hand", &cards);
        readout(ui, top, "Omaha cards", || {
            format!(
                "Board {}. Your hand {}. Hand {} of {total}.",
                card_names(&board),
                card_names(&cards),
                self.selected + 1
            )
        });

        if self.detail.as_ref().is_some_and(|(i, _)| *i != index) {
            self.detail = self.chart.detail(index).map(|d| (index, d));
        }
        if let Some((_, explain)) = &self.detail {
            detail::show(ui, body, explain, row, price);
            return;
        }
        let b = body.shrink(if body.width() < 510. { 16. } else { 24. });
        let Some(o) = row.outcome else {
            heading(
                ui,
                b.min + vec2(0., 14.),
                "No compatible opponent",
                22.,
                GOLD,
            );
            let note = "These cards block every hand in the betting range. Choose another hand or edit the ranges.";
            paragraph(ui, b.with_min_y(b.top() + 48.), note, MUTED);
            readout(ui, b, "blocked", || note.into());
            return;
        };
        let gain = call_gain(price, o);
        let near = gain == 0.;
        let (text, tone) = if near {
            ("Break-even".to_owned(), GOLD)
        } else {
            (
                format!(
                    "{}{} chips",
                    if gain > 0. { "+" } else { "−" },
                    amount(gain.abs())
                ),
                if gain > 0. { MINT } else { CORAL },
            )
        };
        let shares = [
            ("Call vs fold", text, tone),
            ("Your share", percent(o.equity()), TEXT),
            ("You need", percent(price.break_even()), GOLD),
        ];
        for ((name, value, color), (offset, end)) in
            shares.iter().zip([(0., 0.42), (0.42, 0.74), (0.74, 1.)])
        {
            let x = b.left() + b.width() * offset;
            label(ui, pos2(x, b.top() + 8.), name, 15., MUTED);
            let size = (b.width() * 0.052).clamp(18., 29.);
            let width = ui
                .painter()
                .layout_no_wrap(value.clone(), bold(size), *color)
                .size()
                .x;
            let available = b.width() * (end - offset) - 10.;
            heading(
                ui,
                pos2(x, b.top() + 46.),
                value,
                size * (available / width).min(1.),
                *color,
            );
        }
        let why = if near {
            "A call earns about the same as a fold here."
        } else if gain < 0. {
            "Folding saves chips on average against these hands."
        } else if o.win < price.break_even() {
            "Ties make the difference. Half the pot on a tie puts a call ahead."
        } else {
            "Your share beats the price. Calling earns more on average."
        };
        paragraph(ui, b.with_min_y(b.top() + 78.), why, TEXT);
        let y = b.top() + b.height() * 0.41;
        let mut x = b.left();
        let mut summary = String::new();
        for (i, (label_, fraction, color)) in [
            ("Win", o.win, MINT),
            ("Tie", o.tie, GOLD),
            ("Lose", o.loss, BLUE),
        ]
        .into_iter()
        .enumerate()
        {
            let w = b.width() * fraction as f32;
            ui.painter().rect_filled(rect(x, y, w, 12.), 0, color);
            x += w;
            let s = format!("{label_}  {}", percent(fraction));
            label(
                ui,
                pos2(b.left() + b.width() * i as f32 / 3., y + 41.),
                &s,
                if b.width() < 470. { 13. } else { 16. },
                color,
            );
            summary.push_str(&format!("{s}. "));
        }
        let note = format!(
            "Call {} to contest {} chips. A tie returns half the pot. Folding costs nothing more.",
            amount(price.bet()),
            amount(price.pot_if_called())
        );
        paragraph(ui, b.with_min_y(y + 81.), &note, TEXT);
        let terms = "Both seats cover the bet. No rake. Call or fold only.";
        paragraph(ui, b.with_min_y(b.bottom() - 36.), terms, MUTED);
        readout(ui, b, "call outcome", || {
            format!(
                "Call versus fold {}. Your share {}. You need {}. {why} {summary}{note} {terms}",
                shares[0].1, shares[1].1, shares[2].1
            )
        });
    }
}

pub(super) fn amount(v: f64) -> String {
    if !(0.005..1e7).contains(&v) {
        format!("{v:.2e}")
    } else {
        format!("{v:.2}")
    }
}
