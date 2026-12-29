use super::*;

fn physical(i: usize) -> Card {
    (12 - i as u8 % 13) * 4 + (3 - i as u8 / 13)
}

fn arrows(ui: &Ui, cursor: &mut usize) {
    let (row, col) = (*cursor / 13, *cursor % 13);
    use Key::*;
    for key in [ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Home, End] {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
            ui.memory_mut(|m| m.move_focus(FocusDirection::None));
            *cursor = match key {
                ArrowLeft => row * 13 + col.saturating_sub(1),
                ArrowRight => row * 13 + (col + 1).min(12),
                ArrowUp => row.saturating_sub(1) * 13 + col,
                ArrowDown => (row + 1).min(3) * 13 + col,
                Home => 0,
                End => 51,
                _ => unreachable!(),
            };
            break;
        }
    }
}

impl Picker {
    pub(super) fn deck(&mut self, ui: &Ui, r: Rect) -> Option<Card> {
        let h = (r.height() / 4. - 8.).min(99.);
        let w = (r.width() / 13. - 7.).min(h * 0.78);
        let pitch = vec2(w + 7., h.min(w * 1.52) + 9.);
        let area = Rect::from_center_size(r.center(), pitch * vec2(13., 4.));
        let res = hit(ui, area, "three board deck");
        let hot = res
            .hover_pos()
            .or_else(|| res.interact_pointer_pos())
            .filter(|p| area.contains(*p))
            .map(|p| {
                let q = (p - area.min) / pitch;
                (q.x as usize).min(12) + 13 * (q.y as usize).min(3)
            });
        let active = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        let focus = std::mem::take(&mut self.focus);
        if focus || res.clicked() {
            res.request_focus();
        }
        if ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.mouse = true;
        }
        if res.has_focus() && active {
            let old = self.cursor;
            arrows(ui, &mut self.cursor);
            if old != self.cursor {
                self.mouse = false;
            }
        }
        let hot = hot.filter(|_| self.mouse || res.clicked_by(PointerButton::Primary));
        if res.clicked_by(PointerButton::Primary)
            && let Some(i) = hot
        {
            self.cursor = i;
        }
        let chosen = physical(self.cursor);
        if active && res.clicked() {
            self.pick(chosen);
            ui.ctx().request_discard("Show chosen board card");
        }
        let p = ui.painter();
        for i in 0..52 {
            let c = physical(i);
            let t = Rect::from_min_size(
                area.min + vec2((i % 13) as f32, (i / 13) as f32) * pitch,
                pitch,
            )
            .shrink2(vec2(3.5, 4.5));
            card(ui, t, c);
            if let Some(k) = self.cards.iter().position(|&x| x == c) {
                p.rect_filled(t, 7, Color32::from_black_alpha(162));
                let mark = t.right_top() + vec2(-8., 8.);
                p.circle_filled(mark, 9., MINT);
                p.text(mark, Align2::CENTER_CENTER, k + 1, bold(12.), INK);
            }
            if i == self.cursor && res.has_focus() || hot == Some(i) {
                p.rect_stroke(
                    t.expand(3.),
                    8,
                    Stroke::new(
                        2.,
                        if i == self.cursor && res.has_focus() {
                            GOLD
                        } else {
                            MINT
                        },
                    ),
                    StrokeKind::Inside,
                );
            }
        }
        res.widget_info(|| {
            let tip = if self.cards.contains(&chosen) {
                "Already on board"
            } else if self.target().is_none() {
                "Select a board card to replace"
            } else {
                "Return to add or replace"
            };
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!(
                    "Deck. {}. {tip}. Use arrows to move.",
                    card_names(&[chosen])
                ),
            )
        });
        let candidate = hot
            .map(physical)
            .or_else(|| res.has_focus().then_some(chosen));
        candidate.filter(|c| self.target().is_some() && !self.cards.contains(c))
    }
}
