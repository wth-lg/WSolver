use super::*;

impl Draft {
    pub(super) fn switch_mode(&mut self, ui: &Ui) {
        self.suits = !self.suits;
        self.focus = true;
        self.error = None;
        ui.ctx().request_discard("Change range detail");
    }

    pub(super) fn show_suits(&mut self, ui: &Ui, area: Rect) {
        let rows = match (self.selected / 13).cmp(&(self.selected % 13)) {
            std::cmp::Ordering::Less => 2.,
            std::cmp::Ordering::Equal => 3.,
            std::cmp::Ordering::Greater => 6.,
        };
        let width = (area.width() - 8.) / 2.;
        let top = area.top();
        let step = ((area.height() - 37.) / rows).min(84.);
        let hands = (0..self.weights.len())
            .filter(|&id| class_index(id) == Some(self.selected))
            .collect::<Vec<_>>();
        for (i, id) in hands.into_iter().enumerate() {
            let x = area.left() + (i % 2) as f32 * (width + 8.);
            let y = top + (i / 2) as f32 * step;
            let b = rect(x, y, width, step - 6.);
            if self.suit_button(ui, b, id) {
                self.update(std::iter::once(id), self.brush);
            }
        }
        let foot = area.with_min_y(area.bottom() - 30.);
        let tip = "Board cards block hands. Done returns to the range.";
        label(ui, foot.left_center(), tip, 14., MUTED);
        readout(ui, foot, "suit note", || tip.into());
    }

    fn suit_button(&self, ui: &Ui, b: Rect, id: usize) -> bool {
        let cards = combo_cards(id);
        let live = self.live[self.selected].contains(&id);
        let p = ui.painter();
        let w = self.weights[id];
        let key = ("edit suit", id);
        let text = weight(w);
        let mut stroke = LINE;
        let mut clicked = false;
        if live {
            let resp = hit(ui, b, key);
            resp.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Set {}", card_names(&cards)))
            });
            let resp = resp.on_hover_text(format!(
                "{}   ·   {text}. Apply {}%",
                card_names(&cards),
                self.brush
            ));
            if resp.has_focus() {
                stroke = TEXT;
            } else if resp.hovered() {
                stroke = BLUE;
            }
            clicked = resp.clicked();
            readout(ui, b, ("hand weight", id), || {
                format!("{} included {text}", card_names(&cards))
            });
        } else {
            readout(ui, b, key, || {
                format!("{} blocked by the board", card_names(&cards))
            });
        }
        p.rect_filled(
            b,
            7,
            if !live {
                BG
            } else if w > 0. {
                rgb(18, 57, 59)
            } else {
                WELL
            },
        );
        outline(ui, b, 7, stroke);
        let h = (b.height() - 11.).min(50.);
        let width = h * 0.72;
        for (i, c) in cards.into_iter().enumerate() {
            let a = rect(
                b.left() + 9. + i as f32 * (width + 4.),
                b.center().y - h / 2. - 1.,
                width,
                h,
            );
            card(ui, a, c);
            if !live {
                p.rect_filled(a, 5, Color32::from_black_alpha(121));
            }
        }
        let end = b.right_center() - vec2(11., 0.);
        if live {
            right(ui, end, &text, 16., if w > 0. { MINT } else { MUTED });
            if w > 0. {
                p.rect_filled(
                    rect(
                        b.left() + 5.,
                        b.bottom() - 4.,
                        ((b.width() - 10.) * w).max(1.),
                        3.,
                    ),
                    2,
                    MINT,
                );
            }
        } else {
            right(ui, end, "Blocked", 14., MUTED);
        }
        clicked
    }
}

fn weight(w: f32) -> String {
    let p = f64::from(w) * 100.;
    if w > 0. && p < 0.001 {
        "<0.001%".into()
    } else if w < 1. && p > 99.999 {
        ">99.999%".into()
    } else {
        let s = format!("{p:.3}");
        format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
    }
}
