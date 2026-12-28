use super::*;

pub(super) struct Grid {
    pub saved: Vec<u8>,
    selected: usize,
    action: usize,
}

impl Grid {
    pub fn new(saved: Vec<u8>) -> Self {
        Self {
            saved,
            selected: 0,
            action: 0,
        }
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        (d, paid): (&Decision, f32),
        cards: &[u8],
        rows: &[Row],
        lens: usize,
    ) {
        let (x, y) = (r.left(), r.top());
        if d.actions().len() > 1
            && (button(
                ui,
                rect(r.right() - 106., y + 50., 106., 34.),
                "Next move",
                None,
            ) || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::M)))
        {
            self.action = (self.action + 1) % d.actions().len();
        }
        let a = d.actions()[self.action];
        let name = action_name(a, paid);
        let cost = format!("Add {} bb", chips(a.amount - paid));
        heading(ui, pos2(x, y + 59.), &name, 17., TEXT);
        label(ui, pos2(x, y + 78.), &cost, 14., MUTED);
        readout(ui, rect(x, y + 44., 188., 44.), "grid move", || {
            format!("{name}. {cost}")
        });

        let action = self.action;
        let rate = |i: usize| rows[i].mixes[lens].ok()?.frequency(action);
        let measured = (0..rows.len()).filter_map(|i| Some((i, rate(i)?)));
        for (j, (title, end)) in [
            ("High", measured.clone().max_by(|a, b| a.1.total_cmp(&b.1))),
            ("Low", measured.clone().min_by(|a, b| a.1.total_cmp(&b.1))),
        ]
        .into_iter()
        .enumerate()
        {
            if let Some((i, f)) = end {
                let text = format!("{title}   {}   {}", card_name(cards[i]), chance(f));
                let b = keyed_button(
                    ui,
                    rect(r.right() - 466. + j as f32 * 176., y + 50., 168., 34.),
                    &text,
                    None,
                    title,
                );
                b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &text));
                if b.clicked() {
                    self.selected = i;
                }
            }
        }

        let top = self.tiles(ui, r.with_min_y(y + 95.), cards, rows, lens, &name);
        self.detail(ui, r.with_min_y(top), cards, rows, lens, &name);
        let street = if cards.len() == 48 {
            "rivers on this turn"
        } else {
            "turns on this flop"
        };
        let note = format!(
            "{} of {} {street} measured. Chance uses both ranges before the deal. Reach is the share of starts on this line for this view. Rates weight only trained hands by reach, once per card.",
            measured.count(),
            cards.len()
        );
        let foot = r.with_min_y(top + 94.);
        paragraph(ui, foot, &note, MUTED);
        let hint = "H   Switch range and hand      ·      M   Next move      ·      Select a dash to see why a rate is missing.";
        label(ui, pos2(x, top + 137.), hint, 13., TEXT);
        readout(ui, foot, "grid coverage", || format!("{note} {hint}"));
    }

    fn tiles(
        &mut self,
        ui: &Ui,
        r: Rect,
        cards: &[u8],
        rows: &[Row],
        lens: usize,
        name: &str,
    ) -> f32 {
        let w = (r.width() + 4.) / 13.;
        let h = ((r.height() - 148.) / 4.).min(74.);
        for suit in 0..4 {
            for rank in (0..13).rev() {
                let c = rank * 4 + suit;
                let tile = rect(
                    r.left() + f32::from(12 - rank) * w,
                    r.top() + f32::from(suit) * h,
                    w - 4.,
                    h - 4.,
                );
                let Some(i) = cards.iter().position(|&card| card == c) else {
                    ui.painter().text(
                        tile.center(),
                        Align2::CENTER_CENTER,
                        card_name(c),
                        bold(14.),
                        MUTED,
                    );
                    continue;
                };
                let b = hit(ui, tile, ("grid card", c));
                let selected = i == self.selected;
                let f = rows[i].mixes[lens]
                    .ok()
                    .and_then(|m| m.frequency(self.action));
                let text = f.map_or_else(|| "—".into(), chance);
                b.widget_info(|| {
                    WidgetInfo::selected(
                        Role::RadioButton,
                        true,
                        selected,
                        format!(
                            "{}, {name}, {}",
                            card_names(&[c]),
                            unavailable(rows[i].mixes[lens], rows[i].chance).unwrap_or(&text)
                        ),
                    )
                });
                if b.clicked() {
                    self.selected = i;
                    ui.ctx().request_discard("Inspect card");
                }
                let fill = f.map_or(WELL, |p| {
                    rgb(26, 43 + (p * 67.) as u8, 63 + (p * 38.) as u8)
                });
                ui.painter().rect_filled(tile, 5, fill);
                if selected {
                    outline(ui, tile, 5, GOLD);
                }
                if b.has_focus() || b.hovered() {
                    outline(ui, tile.shrink(2.), 4, TEXT);
                }
                let center = tile.center();
                ui.painter().text(
                    center - vec2(0., 9.),
                    Align2::CENTER_CENTER,
                    card_name(c),
                    bold(15.),
                    if selected { GOLD } else { TEXT },
                );
                ui.painter().text(
                    center + vec2(0., 10.),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(12.),
                    TEXT,
                );
            }
        }

        r.top() + 4. * h
    }

    fn detail(&self, ui: &Ui, r: Rect, cards: &[u8], rows: &[Row], lens: usize, name: &str) {
        let (x, top) = (r.left(), r.top());
        let dx = (r.width() - 98.) / 5.;
        let col = |i: usize| r.right() - 10. - (4 - i) as f32 * dx;
        for (j, title) in ["Chance", "Reach", "Hand rows", "Measured", "Move rate"]
            .into_iter()
            .enumerate()
        {
            right(ui, pos2(col(j), top + 12.), title, 14., MUTED);
        }
        let i = self.selected;
        for (j, (title, odds, mix)) in [
            (card_name(cards[i]), rows[i].chance, rows[i].mixes[lens]),
            (
                "Pooled".into(),
                rows.iter().map(|row| row.chance).sum(),
                Row::total(rows, lens),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let cy = top + 39. + j as f32 * 32.;
            let area = rect(x, cy - 15., r.width(), 30.);
            ui.painter()
                .rect_filled(area, 5, if j == 0 { WELL } else { rgb(24, 57, 61) });
            heading(
                ui,
                pos2(x + 9., cy),
                &title,
                15.,
                if j == 0 { GOLD } else { MINT },
            );
            right(ui, pos2(col(0), cy), pct(odds), 15., TEXT);
            let mut text = if j == 0 {
                card_names(&[cards[i]])
            } else {
                title
            };
            text += &format!(". Chance {}. ", pct(odds));
            if let Ok(m) = mix {
                right(ui, pos2(col(1), cy), pct(m.reach()), 15., TEXT);
                right(ui, pos2(col(2), cy), m.hands, 15., TEXT);
                text += &format!("Reach {}. Measured hand rows {}. ", pct(m.reach()), m.hands);
                if m.reach() > 0. {
                    let coverage = chance(m.measured / m.reach());
                    right(ui, pos2(col(3), cy), &coverage, 15., TEXT);
                    text += &format!("{coverage} of reach measured. ");
                }
            }
            if let Some(why) = unavailable(mix, odds) {
                right(ui, pos2(col(4), cy), why, 14., GOLD);
                text += why;
            } else if let Ok(m) = mix {
                let freq = chance(m.frequency(self.action).unwrap());
                right(ui, pos2(col(4), cy), &freq, 16., MINT);
                text += &format!("{name} at {freq}.");
            }
            readout(ui, area, ("grid detail", j), || text.clone());
        }
    }
}
