use super::*;

impl Chart {
    pub(super) fn grid(&mut self, ui: &Ui, r: Rect, colors: &[Color32]) {
        let stride = (r.size() + vec2(2., 2.)) / 13.;
        let tile = |i: usize| {
            Rect::from_min_size(
                r.min + vec2((i % 13) as f32 * stride.x, (i / 13) as f32 * stride.y),
                stride - vec2(2., 2.),
            )
        };
        let resp = hit(ui, r, "range grid");
        let hot = resp
            .hover_pos()
            .and_then(|p| (0..169).find(|&i| tile(i).contains(p)));
        if std::mem::take(&mut self.focus) || resp.clicked() {
            resp.request_focus();
        }
        if resp.clicked_by(PointerButton::Primary)
            && let Some(i) = hot
        {
            self.selected = i;
        }
        if resp.has_focus() {
            let (row, col) = (self.selected / 13, self.selected % 13);
            for (key, next) in [
                (Key::ArrowUp, row.saturating_sub(1) * 13 + col),
                (Key::ArrowDown, (row + 1).min(12) * 13 + col),
                (Key::ArrowLeft, row * 13 + col.saturating_sub(1)),
                (Key::ArrowRight, row * 13 + (col + 1).min(12)),
            ] {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    ui.memory_mut(|m| m.move_focus(FocusDirection::None));
                    self.selected = next;
                }
            }
        }
        let name = class(self.selected);
        resp.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("Range grid. {name}. Use the arrow keys to browse."),
            )
        });
        let p = ui.painter();
        for (i, cell) in self.cells.iter().enumerate() {
            let b = tile(i);
            let selected = i == self.selected;
            let present = !cell.indices.is_empty();
            let active = cell.deal_share > 0.;
            let bg = if selected {
                TEXT
            } else if !present {
                WELL
            } else if !active {
                rgb(44, 50, 65)
            } else {
                let high = cell
                    .mix
                    .iter()
                    .enumerate()
                    .max_by(|(_, x), (_, y)| x.total_cmp(y))
                    .unwrap()
                    .0;
                let c = colors[high];
                rgb(12 + c.r() / 4, 18 + c.g() / 4, 27 + c.b() / 4)
            };
            p.rect_filled(b, 4, bg);
            let line = if active {
                (b.height() * 0.18).clamp(3., 8.)
            } else {
                0.
            };
            if active {
                stripe(
                    ui,
                    rect(b.left() + 1., b.bottom() - line, b.width() - 2., line),
                    &cell.mix,
                    colors,
                );
            }
            let ink = if selected {
                INK
            } else if active {
                TEXT
            } else if present {
                MUTED
            } else {
                rgb(109, 123, 145)
            };
            p.text(
                b.center() - vec2(0., line * 0.5),
                Align2::CENTER_CENTER,
                class(i),
                bold((b.width() * 0.33).clamp(11., 16.)),
                ink,
            );
            if selected && resp.has_focus() {
                outline(ui, b.expand(0.5), 4, TEXT);
                outline(ui, b.shrink(1.5), 3, INK);
            } else if Some(i) == hot {
                outline(ui, b, 4, BLUE);
            }
        }
    }
}

pub(super) fn stripe(ui: &Ui, r: Rect, mix: &[f64], colors: &[Color32]) {
    let mut x = r.left();
    for (&v, &c) in mix.iter().zip(colors) {
        let next = (x + v as f32 * r.width()).min(r.right());
        if next > x {
            ui.painter()
                .rect_filled(r.with_min_x(x).with_max_x(next), 0, c);
        }
        x = next;
    }
}
