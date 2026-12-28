use super::*;

impl Snapshot {
    pub(in super::super) fn show(&self, ui: &mut Ui, answer: &Answer, back: &str) -> Rect {
        let available = ui.ctx().content_rect().size() - Vec2::splat(100.);
        let wide = available.x >= 1100.;
        let height = if wide {
            520. + 48. * self.choices.len().saturating_sub(3) as f32
        } else {
            550. + 48. * self.choices.len().saturating_sub(2) as f32
        };
        let r = ui.allocate_space(available.min(vec2(1140., height))).1;
        ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
            node.set_modal();
            node.set_label("Answer details");
        });
        heading(ui, r.min + vec2(0., 17.), "Answer details", 23., TEXT);
        let opening = ui
            .ctx()
            .read_response(ui.make_persistent_id(back))
            .is_none();
        if button(ui, rect(r.right() - 158., r.top(), 158., 35.), back, None) && !repeating(ui) {
            ui.close();
        }
        self.summary(ui, r.with_max_y(r.top() + 104.), answer.grade);
        self.status(ui, r.with_min_y(r.bottom() - 54.), answer.grade);

        let body = r.with_min_y(r.top() + 104.).with_max_y(r.bottom() - 60.);
        let mut child = ui.new_child(UiBuilder::new().id_salt("answer body").max_rect(body));
        child.shrink_clip_rect(body);
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
        if opening {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let scroll = scroll.show(&mut child, |ui| {
            match shortcut(ui) {
                Some(Key::PageDown) => ui.scroll_with_delta(vec2(0., -body.height() * 0.8)),
                Some(Key::PageUp) => ui.scroll_with_delta(vec2(0., body.height() * 0.8)),
                _ => {}
            }
            let top = ui.cursor().min;
            let width = ui.available_width() - 12.;
            let cards = Rect::from_min_size(top, vec2(width, 105.));
            let mut paid = [0.; 2];
            let mut line = format!("{} start", answer.street());
            for &Step { player, action } in &self.line {
                paid[player] = action.amount;
                let actor = ["OOP", "IP"][player];
                let name = move_label(&action, 0).0;
                line.push_str(&format!("   ›   {actor} {name}"));
                if action.kind != Kind::Check {
                    line.push_str(" bb");
                }
            }
            self.cards(ui, cards, answer, paid);
            let reach = line_reach(self.line_probability);
            let line_rect = rect(top.x, cards.bottom(), width, 32.);
            let end = ui.painter().text(
                line_rect.right_center(),
                Align2::RIGHT_CENTER,
                &reach,
                FontId::proportional(14.),
                MUTED,
            );
            ui.painter().text(
                line_rect.left_center(),
                Align2::LEFT_CENTER,
                &line,
                fit(ui, &line, 15., end.left() - top.x - 16.),
                TEXT,
            );
            readout(ui, line_rect, "answer line", || format!("{line}. {reach}."));
            let table = rect(
                top.x,
                line_rect.bottom() + 4.,
                if wide { width - 443. } else { width },
                0.,
            );
            let bottom = self.table(ui, table, Some(answer.grade));
            let notes = if wide {
                pos2(table.right() + 24., table.top())
            } else {
                pos2(top.x, bottom + 10.)
            };
            let end = self.notes(ui, notes, cards.right(), wide, answer.grade);
            ui.allocate_space(vec2(width, end.max(bottom) - top.y));
        });
        if scroll.content_size.y > body.height() {
            let tip = "Scroll or use Page Up / Page Down";
            right(ui, r.right_bottom() - vec2(0., 12.), tip, 14., MUTED);
            readout(ui, r.with_min_y(r.bottom() - 24.), "scroll hint", || {
                tip.into()
            });
        }
        r
    }

    fn summary(&self, ui: &Ui, r: Rect, grade: Grade) {
        let (verdict, ink) = match grade {
            Grade::Missed => ("Provisional · Ungraded", GOLD),
            Grade::Close(_) => ("Close · within 0.01 bb", MINT),
            other => other.label(),
        };
        let choice = &self.choices[self.chosen];
        let mut name = move_label(&choice.action, self.chosen).0;
        if !matches!(choice.action.kind, Kind::Check | Kind::Fold) {
            name.push_str(" bb");
        }
        let loss = bb(choice.loss.into());
        for (i, (title, value, color)) in [
            ("Your choice", name, TEXT),
            ("Grade", verdict.to_owned(), ink),
            ("Estimated loss", format!("{loss} bb"), TEXT),
        ]
        .into_iter()
        .enumerate()
        {
            let p = r.min + vec2(i as f32 * r.width() / 3., 54.);
            label(ui, p, title, 14., MUTED);
            ui.painter().text(
                p + vec2(0., 26.),
                Align2::LEFT_CENTER,
                &value,
                fit(ui, &value, 21., r.width() / 3. - 12.),
                color,
            );
        }
        readout(ui, r.with_min_y(r.top() + 40.), "answer summary", || {
            format!(
                "You chose {}. {verdict}. Estimated loss {loss} {}. Press Escape to return.",
                choice.spoken_action(),
                units(choice.loss)
            )
        });
    }

    fn status(&self, ui: &Ui, r: Rect, grade: Grade) {
        let method = self.compact.map_or_else(
            || "Native".to_owned(),
            |s| format!("Compact · {}", schedule_name(s.schedule())),
        );
        let locks = if self.locked {
            "With locks"
        } else {
            "No locks"
        };
        let (status, color) = if matches!(grade, Grade::Missed) {
            ("Target missed · Excluded from totals", GOLD)
        } else {
            ("Target met", MINT)
        };
        let gap = if !self.gap.is_finite() || self.gap < 0. {
            "Gap unavailable".to_owned()
        } else if self.gap >= 0.000001 && (self.gap - f64::from(self.target)).abs() < 0.0005 {
            format!("Gap {:.6}% pot", self.gap)
        } else {
            format!("Gap {}% pot", bb(self.gap))
        };
        let info = format!(
            "{method}   ·   {locks}   ·   {gap}   ·   Target {}% pot",
            chips(self.target)
        );
        let note = gap_note(self.locked);
        ui.painter()
            .hline(r.x_range(), r.top(), Stroke::new(1., LINE));
        label(ui, r.min + vec2(0., 19.), &info, 14., TEXT);
        right(ui, r.right_top() + vec2(0., 19.), status, 14., color);
        label(ui, r.min + vec2(0., 42.), note, 14., MUTED);
        readout(ui, r, "answer status", || {
            format!("{info}. {status}. {note}")
        });
    }

    fn cards(&self, ui: &Ui, r: Rect, answer: &Answer, paid: [f32; 2]) {
        ui.painter().rect_filled(r, 10, WELL);
        let p = r.min + vec2(16., 19.);
        for (offset, name, cards) in [
            (0., "Board", answer.board.as_slice()),
            (300., "Your hand", &answer.hand[..]),
        ] {
            label(ui, p + vec2(offset, 0.), name, 14., MUTED);
            for (i, &c) in cards.iter().enumerate() {
                card(
                    ui,
                    rect(p.x + offset + i as f32 * 53., p.y + 17., 46., 61.),
                    c,
                );
            }
        }
        let seat = p + vec2(456., 0.);
        let own = paid[usize::from(answer.ip)];
        label(ui, seat, format!("You · {}", answer.position()), 14., MUTED);
        let pot = self.start_pot + paid[0] + paid[1];
        let behind = self.stack - own;
        heading(
            ui,
            seat + vec2(0., 31.),
            format!("Pot  {} bb", display_chips(pot)),
            18.,
            TEXT,
        );
        label(
            ui,
            seat + vec2(0., 62.),
            format!("{} bb behind", display_chips(behind)),
            15.,
            TEXT,
        );
        let call = self.choices.iter().find(|c| c.action.kind == Kind::Call);
        let price = |spoken| {
            call.map_or_else(
                || "Free to check".to_owned(),
                |c| {
                    let more = if own > 0. { " more" } else { "" };
                    let unit = if spoken { units(c.action.amount) } else { "bb" };
                    format!("{} {unit}{more} to call", display_chips(c.action.amount))
                },
            )
        };
        readout(ui, r, "answer cards", || {
            format!(
                "The board shows {}. You hold {}. {}. Pot {} {}. {} {} behind. {}.",
                card_names(&answer.board),
                card_names(&answer.hand),
                answer.position(),
                display_chips(pot),
                units(pot),
                display_chips(behind),
                units(behind),
                price(true)
            )
        });
        let price = price(false);
        ui.painter().text(
            r.right_center() - vec2(18., 0.),
            Align2::RIGHT_CENTER,
            &price,
            fit(ui, &price, 18., 218.),
            MINT,
        );
    }
}
