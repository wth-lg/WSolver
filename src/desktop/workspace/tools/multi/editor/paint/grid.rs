use super::*;

pub(super) struct Stroke {
    last: usize,
    brush: u8,
    pub saved: bool,
}

impl Draft {
    fn segment(&mut self, to: usize) {
        let Some(Stroke { last, brush, .. }) = &mut self.stroke else {
            return;
        };
        let from = std::mem::replace(last, to);
        let brush = *brush;
        self.selected = to;
        let (r, c) = ((from / 13) as i32, (from % 13) as i32);
        let (dr, dc) = ((to / 13) as i32 - r, (to % 13) as i32 - c);
        let count = dr.abs().max(dc.abs()).max(1);
        let mut ids = Vec::new();
        for step in 1..=count {
            let t = step as f32 / count as f32;
            let row = r + (dr as f32 * t).round() as i32;
            let col = c + (dc as f32 * t).round() as i32;
            ids.extend_from_slice(&self.live[(row * 13 + col) as usize]);
        }
        self.update(ids.into_iter(), brush);
    }

    fn gesture(&mut self, ui: &Ui, matrix: &Matrix, res: &Response, hot: Option<usize>) {
        let pointer = res.clicked_by(PointerButton::Primary) || res.secondary_clicked();
        if self.suits {
            self.stroke = None;
            if let Some(i) = hot
                && (pointer || res.is_pointer_button_down_on())
            {
                self.selected = i;
            }
            return;
        }
        let (start, button, position) = ui.input(|i| {
            (
                i.pointer.any_pressed(),
                if i.pointer.secondary_down() || i.pointer.secondary_released() {
                    0
                } else {
                    self.brush
                },
                i.pointer.interact_pos(),
            )
        });
        let down = res.is_pointer_button_down_on();
        if self.stroke.is_none() {
            if (start && down || pointer)
                && let Some(last) = hot
            {
                self.stroke = Some(Stroke {
                    last,
                    brush: button,
                    saved: false,
                });
                self.segment(last);
            } else if res.clicked() && !pointer {
                self.update(self.live[self.selected].clone().into_iter(), self.brush);
            }
        }
        if let Some(p) = position
            && matrix.area().contains(p)
        {
            if let Some(to) = matrix.at(p)
                && self.stroke.as_ref().is_some_and(|s| s.last != to)
            {
                self.segment(to);
            }
        } else {
            self.stroke = None;
        }
        if !down {
            self.stroke = None;
        }
    }

    pub(super) fn grid(&mut self, ui: &Ui, matrix: &Matrix) {
        let active = self.groups.is_none() && ui.memory(|m| m.allows_interaction(ui.layer_id()));
        let sense = if active {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let res = ui
            .interact(matrix.area(), ui.make_persistent_id("paint hands"), sense)
            .on_hover_cursor(if !active {
                CursorIcon::Default
            } else if self.suits {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Crosshair
            });
        let hot = res
            .interact_pointer_pos()
            .or_else(|| res.hover_pos())
            .and_then(|p| matrix.at(p));
        if std::mem::take(&mut self.focus) || res.clicked() {
            res.request_focus();
        }
        if res.has_focus() && active {
            Matrix::navigate(ui, &mut self.selected, |i| {
                self.live[i].iter().any(|&k| self.weights[k] > 0.)
            });
        }
        if active {
            self.gesture(ui, matrix, &res, hot);
        } else {
            self.stroke = None;
        }
        if self.groups.is_none() {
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
        }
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
            if let Some(group) = &self.groups {
                if group.matches(i) {
                    outline(ui, b, 4, GOLD);
                } else {
                    p.rect_filled(b, 4, Color32::from_black_alpha(110));
                }
            } else if self.selected == i {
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
