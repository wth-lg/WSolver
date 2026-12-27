use super::*;
impl Chart {
    pub(super) fn list(&mut self, ui: &mut Ui, p: Pos2) {
        heading(ui, p + vec2(6., 11.), "Equity interval", 15., TEXT);
        for s in 0..2 {
            heading(
                ui,
                p + vec2(185. + s as f32 * 113., 11.),
                format!("{} share", SEAT[s]),
                14.,
                COLOR[s],
            );
        }
        let mut reset = std::mem::take(&mut self.reveal);
        for (i, title) in BANDS.into_iter().enumerate() {
            let tile = rect(p.x, p.y + 27. + i as f32 * 29., 365., 27.);
            let response = hit(ui, tile, ("equity band", i));
            response
                .widget_info(|| WidgetInfo::selected(Role::Button, true, self.band == i, title));
            if response.clicked() {
                self.band = i;
                reset = true;
            }
            let active = self.band == i;
            let hot = response.hovered() || response.has_focus();
            ui.painter().rect_filled(
                tile,
                6,
                if active {
                    rgb(37, 61, 76)
                } else if hot {
                    LINE
                } else {
                    WELL
                },
            );
            if hot {
                outline(ui, tile, 6, MUTED);
            }
            let at = tile.left_center();
            label(ui, at + vec2(8., 0.), title, 14., TEXT);
            for (s, c) in self.curves.iter().enumerate() {
                let x = at.x + 142. + s as f32 * 113.;
                let track = rect(x, at.y - 2.5, 34., 5.);
                ui.painter().rect_filled(track, 3, LINE);
                ui.painter().rect_filled(
                    track.with_max_x(x + 34. * c.shares[i] as f32),
                    3,
                    COLOR[s],
                );
                right(
                    ui,
                    pos2(x + 102., at.y),
                    percent(c.shares[i], c.bands[i].len() == c.points.len()),
                    13.,
                    COLOR[s],
                );
            }
        }
        for (s, c) in self.curves.iter().enumerate() {
            let count = c.bands[self.band].len();
            let title = format!(
                "{}  ·  {count} {}",
                SEAT[s],
                if count == 1 { "hand" } else { "hands" }
            );
            if button(
                ui,
                rect(p.x + s as f32 * 186., p.y + 182., 179., 31.),
                &title,
                (s == self.seat).then_some(COLOR[s]),
            ) {
                self.seat = s;
                reset = true;
            }
        }
        let c = &self.curves[self.seat];
        let range = &c.bands[self.band];
        let head = p + vec2(0., 232.);
        let select = if range.len() > 5 {
            "Select a hand  ·  scroll"
        } else {
            "Select a hand"
        };
        label(ui, head + vec2(8., 0.), select, 13., MUTED);
        right(ui, head + vec2(241., 0.), "Deal share", 13., MUTED);
        right(ui, head + vec2(338., 0.), "Equity", 13., MUTED);
        let body = rect(p.x, p.y + 246., 365., 190.);
        ui.painter().rect_filled(body, 9, WELL);
        if range.is_empty() {
            label(
                ui,
                body.min + vec2(14., 23.),
                format!("No {} hands in this interval.", SEAT[self.seat]),
                14.,
                MUTED,
            );
            return;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(body.shrink(4.))
                .id_salt("equity list"),
        );
        child.shrink_clip_rect(body);
        let mut scroll = ScrollArea::vertical();
        if reset {
            let index = self.pin.rows[self.seat];
            let first = if range.contains(&index) {
                (index - range.start).saturating_sub(2)
            } else {
                0
            };
            scroll = scroll
                .vertical_scroll_offset(first as f32 * (31. + child.spacing().item_spacing.y));
        }
        scroll.show_rows(&mut child, 31., range.len(), |ui, visible| {
            for i in visible {
                let index = range.start + i;
                let hand = &c.points[index];
                let (_, tile) = ui.allocate_space(vec2(344., 31.));
                let response = hit(ui, tile, ("equity row", self.seat, index));
                let active = self.pin.rows[self.seat] == index;
                response
                    .widget_info(|| WidgetInfo::selected(Role::Button, true, active, &hand.name));
                if response.clicked() {
                    self.pin = Pin::at(&self.curves, (hand.end - 0.5 * hand.share).clamp(0., 1.));
                    // A tiny interval may have no distinct midpoint in f64.
                    self.pin.rows[self.seat] = index;
                    ui.ctx().request_discard("Pinned exact hand");
                }
                if active || response.hovered() || response.has_focus() {
                    outline(ui, tile, 6, if active { COLOR[self.seat] } else { MUTED });
                }
                let a = tile.left_center();
                combo(ui, rect(a.x + 4., a.y - 12., 56., 24.), hand.cards);
                label(ui, a + vec2(66., 0.), &hand.name, 14., TEXT);
                right(
                    ui,
                    a + vec2(237., 0.),
                    percent(hand.share, c.points.len() == 1),
                    14.,
                    TEXT,
                );
                right(
                    ui,
                    a + vec2(334., 0.),
                    equity(hand.outcome),
                    14.,
                    COLOR[self.seat],
                );
            }
        });
    }
}
