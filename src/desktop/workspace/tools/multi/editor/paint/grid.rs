use super::*;

impl Draft {
    pub(super) fn grid(&mut self, ui: &Ui, matrix: &Matrix) {
        let res = hit(ui, matrix.area(), "paint hands").on_hover_cursor(if self.suits {
            CursorIcon::PointingHand
        } else {
            CursorIcon::Crosshair
        });
        let hot = res.hover_pos().and_then(|p| matrix.at(p));
        if std::mem::take(&mut self.focus) || res.clicked() {
            res.request_focus();
        }
        if res.has_focus() && ui.memory(|m| m.allows_interaction(ui.layer_id())) {
            Matrix::navigate(ui, &mut self.selected, |i| {
                self.live[i].iter().any(|&k| self.weights[k] > 0.)
            });
        }
        if res.clicked()
            && let Some(i) = if res.clicked_by(PointerButton::Primary) {
                hot
            } else {
                Some(self.selected)
            }
        {
            self.selected = i;
            if !self.suits {
                self.update(self.live[i].clone().into_iter(), self.brush);
            }
        }
        let name = class(self.selected);
        res.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                if self.suits {
                    format!("Suit grid. {name}. Use arrows to choose a hand class.")
                } else {
                    format!("Paint grid. {name}. Press Return to set {}%.", self.brush)
                },
            )
        });
        let p = ui.painter();
        for (i, ids) in self.live.iter().enumerate() {
            let b = matrix.tile(i);
            let avg = ids.iter().map(|&k| self.weights[k]).sum::<f32>() / ids.len().max(1) as f32;
            let fill = if ids.is_empty() {
                BG
            } else if i % 14 == 0 {
                rgb(41, 50, 69)
            } else {
                WELL
            };
            p.rect_filled(b, 4, fill);
            if avg > 0. {
                let painted = b.with_max_x((b.left() + b.width() * avg).max(b.left() + 1.));
                p.rect_filled(painted, 4, rgb(17, 104, 99));
                let mark = painted.with_min_y(b.bottom() - 3.);
                p.rect_filled(mark, 0, MINT);
            }
            let ink = if ids.is_empty() {
                rgb(116, 129, 150)
            } else if avg > 0. {
                TEXT
            } else {
                MUTED
            };
            p.text(
                b.center(),
                Align2::CENTER_CENTER,
                class(i),
                bold((b.width() * 0.33).clamp(11., 16.)),
                ink,
            );
            if self.selected == i {
                outline(
                    ui,
                    b.expand(0.5),
                    4,
                    if res.has_focus() { TEXT } else { BLUE },
                );
                outline(ui, b.shrink(1.5), 3, INK);
            } else if Some(i) == hot {
                outline(
                    ui,
                    b,
                    4,
                    if self.suits {
                        BLUE
                    } else if self.brush == 0 {
                        CORAL
                    } else {
                        MINT
                    },
                );
            }
        }
    }
}
