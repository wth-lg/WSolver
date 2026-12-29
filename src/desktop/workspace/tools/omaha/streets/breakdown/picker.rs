use super::*;

impl Mix {
    pub(super) fn choose(&mut self, ui: &Ui, r: Rect, side: Rect) {
        let selected = self.picker.as_ref().unwrap();
        let next = self.filters.with_cards(selected);
        let group = self.book.group(|row| next.accepts(row));
        let mut weights = [0.; 52];
        for &i in &group.members {
            let row = &self.book.rows()[i];
            for c in row.cards {
                weights[c as usize] += row.share;
            }
        }
        heading(
            ui,
            r.min + vec2(0., 17.),
            "Which cards must be in the hand?",
            19.,
            TEXT,
        );
        let clear = button(
            ui,
            rect(r.right() - 110., r.top(), 110., 34.),
            "Clear cards",
            None,
        );
        let note = "Each number shows how often that card appears in the matching hands.";
        label(ui, r.min + vec2(0., 54.), note, 14., MUTED);
        readout(
            ui,
            r.with_max_y(r.top() + 65.).with_max_x(r.right() - 115.),
            "picker prompt",
            || format!("Choose up to four cards. {note}"),
        );
        let dy = ((r.height() - 100.) / 4.).min(107.);
        let dx = r.width() / 13.;
        let mut choose = None;
        for c in 0..52u8 {
            let cell = rect(
                r.left() + dx * f32::from(12 - c / 4),
                r.top() + 70. + dy * f32::from(c % 4),
                dx,
                dy,
            )
            .shrink(2.);
            let p = (weights[c as usize] / group.share).min(1.);
            if tile(
                ui,
                cell,
                c,
                p,
                selected.contains(&c),
                self.board.contains(&c),
            ) {
                choose = Some(c);
            }
        }
        let hint = "Grey cards are unavailable. Every hand contains four cards, so the percentages overlap.";
        label(ui, r.left_bottom() - vec2(0., 10.), hint, 14., MUTED);
        readout(ui, r.with_min_y(r.bottom() - 24.), "card counts", || {
            hint.to_string()
        });

        let x = side.left();
        let y = side.top();
        let count = format!("{} of 4 cards", selected.len());
        heading(ui, pos2(x, y + 16.), &count, 21., TEXT);
        if selected.is_empty() {
            label(
                ui,
                pos2(x, y + 68.),
                "Choose any bright card on the left.",
                15.,
                MUTED,
            );
        } else {
            cards(ui, pos2(x, y + 42.), 46., selected, &[]);
        }
        let group_name = group.members.len().to_string();
        let m = &self.moves[self.action];
        let value = group.actions[self.action];
        let rows = [
            ("Matching hands", group_name),
            ("Share of full range", pct(group.share)),
            (m.rate.as_str(), rate(value.within)),
            (m.share, rate(value.contribution)),
        ];
        heading(ui, pos2(x, y + 140.), &m.name, 17., MINT);
        for (i, (name, value)) in rows.iter().enumerate() {
            let line = y + 175. + i as f32 * 30.;
            label(ui, pos2(x, line), name, 15., MUTED);
            right(ui, pos2(side.right(), line), value, 16., TEXT);
        }
        let info = "A match must contain every selected card. Group filters stay in place.";
        paragraph(ui, rect(x, y + 294., side.width(), 62.), info, MUTED);
        readout(
            ui,
            side.with_max_y(side.bottom() - 50.),
            "card choices",
            || {
                format!(
                    "{count}. {}. {}. {}. {info}",
                    if selected.is_empty() {
                        "Any cards".to_string()
                    } else {
                        card_names(selected)
                    },
                    m.name,
                    rows.iter()
                        .map(|(k, v)| format!("{k} {v}"))
                        .collect::<Vec<_>>()
                        .join(". ")
                )
            },
        );
        let bottom = side.with_min_y(side.bottom() - 42.);
        let (cancel, apply) = bottom.split_left_right_at_fraction(0.40);
        if button(ui, cancel.with_max_x(cancel.right() - 5.), "Cancel", None)
            || shortcut(ui, Key::Escape)
        {
            self.picker = None;
        } else if button(
            ui,
            apply.with_min_x(apply.left() + 5.),
            "Apply cards",
            Some(MINT),
        ) {
            if selected != self.filters.cards() {
                self.apply(ui, next);
            }
            self.picker = None;
        } else if clear {
            self.picker = Some(Vec::new());
        } else if let Some(c) = choose {
            let mut cards = selected.clone();
            if cards.contains(&c) {
                cards.retain(|&v| v != c);
            } else {
                cards.push(c);
                cards.sort_unstable_by(|a, b| b.cmp(a));
            }
            self.picker = Some(cards);
        } else {
            return;
        }
        ui.ctx().request_discard("Refresh the matching hands");
    }
}

fn tile(ui: &Ui, r: Rect, c: Card, p: f64, selected: bool, board: bool) -> bool {
    let w = (r.width() - 9.).min((r.height() - 27.) / 1.36);
    let face = Rect::from_center_size(r.center_top() + vec2(0., 6. + w * 0.68), vec2(w, w * 1.36));
    let caption = r.center_bottom() - vec2(0., 12.);
    let ink = if selected { INK } else { MUTED };
    if p == 0. {
        card(ui, face, c);
        ui.painter()
            .rect_filled(face, 7, Color32::from_rgba_unmultiplied(12, 19, 31, 170));
        let reason = if board { "Board" } else { "—" };
        ui.painter().text(
            caption,
            Align2::CENTER_CENTER,
            reason,
            FontId::proportional(12.),
            MUTED,
        );
        return false;
    }
    let b = hit(ui, r, ("require card", c));
    b.widget_info(|| WidgetInfo::selected(Role::CheckBox, b.enabled(), selected, card_names(&[c])));
    ui.ctx().accesskit_node_builder(b.id, |node| {
        node.set_description(format!("In {} of matching hands", pct(p)))
    });
    if selected || b.hovered() {
        ui.painter()
            .rect_filled(r, 8, if selected { MINT } else { LINE });
    }
    if b.has_focus() {
        outline(ui, r.expand(1.), 9, GOLD);
    }
    card(ui, face, c);
    let short = if p < 0.005 {
        "<1%".into()
    } else if (0.995..1. - 1e-10).contains(&p) {
        ">99%".into()
    } else {
        format!("{:.0}%", 100. * p)
    };
    ui.painter()
        .text(caption, Align2::CENTER_CENTER, short, bold(12.), ink);
    b.on_hover_text(format!(
        "{}  ·  {} of matching hands",
        card_names(&[c]),
        pct(p)
    ))
    .clicked()
}
