use super::*;

impl Preview {
    pub(super) fn pick(&mut self, ui: &Ui, b: Rect) {
        panel(ui, b);
        let r = b.shrink(18.);
        let band = (r.height() * 0.30).clamp(126., 202.);
        let field = r.with_max_y(r.top() + band);
        ui.painter().rect_filled(field, 12, rgb(16, 51, 52));
        let h = (band - 53.).min(124.);
        let w = (h * 0.73).min((r.width() - 104.) / 5.);
        let first = r.left() + 18.;
        heading(ui, pos2(first, r.top() + 19.), "FLOP", 13., MINT);
        heading(
            ui,
            pos2(r.right() - 2. * w - 30., r.top() + 19.),
            "EXAMPLE HAND",
            13.,
            MINT,
        );
        let y = r.top() + 36.;
        if key(ui, Key::ArrowLeft) {
            self.slot = (self.slot + 2) % 3;
        }
        if key(ui, Key::ArrowRight) {
            self.slot = (self.slot + 1) % 3;
        }
        for (j, &c) in self.cards.iter().enumerate() {
            let face = rect(first + (w + 10.) * j as f32, y, w, h);
            let item = hit(ui, face, ("flop card", j));
            let name = format!("Replace card {} · {}", j + 1, card_names(&[c]));
            item.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            if item.clicked() {
                self.slot = j;
            }
            if self.slot == j || item.hovered() || item.has_focus() {
                outline(
                    ui,
                    face.expand(5.),
                    11,
                    if self.slot == j { MINT } else { TEXT },
                );
            }
            card(ui, face, c);
        }
        for (j, &c) in self.hand.iter().enumerate() {
            card(
                ui,
                rect(r.right() - 2. * w - 30. + j as f32 * (w + 10.), y, w, h),
                c,
            );
        }
        readout(ui, field, "flop cards", || {
            format!(
                "Flop {}. Example hand {}.",
                card_names(&self.cards),
                card_names(&self.hand)
            )
        });
        let note = if r.width() < 660. {
            "Select a flop card above, then choose a replacement."
        } else {
            "Select a flop card above or use the arrow keys, then choose its replacement."
        };
        let text = format!("Card {}    ·    {note}", self.slot + 1);
        label(ui, pos2(r.left(), field.bottom() + 28.), &text, 14., MUTED);
        readout(
            ui,
            rect(r.left(), field.bottom() + 9., r.width(), 36.),
            "flop pick",
            || text.clone(),
        );
        let grid = r.with_min_y(field.bottom() + 54.);
        if let Some(c) = select(ui, grid, &self.cards, &self.hand) {
            self.cards[self.slot] = c;
            self.slot = (self.slot + 1) % 3;
            ui.ctx().request_discard("Replace a flop card");
        }
    }
}

pub(super) fn select(ui: &Ui, grid: Rect, used: &[Card], hand: &[Card; 2]) -> Option<Card> {
    let mut selected = None;
    let dx = (grid.width() + 6.) / 13.;
    let dy = (grid.height() + 8.) / 4.;
    for (i, suit) in [3u8, 2, 1, 0].into_iter().enumerate() {
        for j in 0..13u8 {
            let c = 4 * (12 - j) + suit;
            let cell = rect(
                grid.left() + dx * f32::from(j),
                grid.top() + dy * i as f32,
                dx - 6.,
                dy - 8.,
            );
            let h = cell.height().min(cell.width() * 1.48);
            let face = Rect::from_center_size(cell.center(), vec2(cell.width().min(h * 0.86), h));
            if used.contains(&c) || hand.contains(&c) {
                ui.painter().rect_filled(face, 7, WELL);
                let used = if used.contains(&c) {
                    if used.len() == 3 { "Flop" } else { "Out" }
                } else {
                    "Hand"
                };
                ui.painter()
                    .text(face.center(), Align2::CENTER_CENTER, used, bold(11.), MUTED);
                continue;
            }
            let item = hit(ui, cell, ("deal", c));
            item.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Deal {}", card_names(&[c])))
            });
            let hot = item.has_focus() || item.hovered();
            let face = if hot {
                face.translate(vec2(0., -3.))
            } else {
                face
            };
            if hot {
                outline(ui, face.expand(3.), 9, MINT);
            }
            card(ui, face, c);
            if item.clicked() {
                selected = Some(c);
            }
        }
    }
    selected
}
