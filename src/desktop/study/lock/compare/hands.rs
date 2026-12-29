//! Search the report as it was solved, including originally unreachable hands.
use super::*;
use crate::desktop::study::compare::HandQuery;
use chop_solver::cards::parse_card;

const PAGE: usize = 10;

#[derive(Default)]
pub(super) struct Picker {
    opened: Option<usize>,
    text: String,
    cursor: usize,
}

impl Picker {
    pub(super) fn show(
        &mut self,
        row: &mut Ui,
        decision: usize,
        selected: &mut usize,
        combos: &[ComboReport],
        scale: f32,
    ) {
        let (_, r) = row.allocate_space(vec2(134., 34.));
        let name = &combos[*selected].cards;
        let b = hit(row, r, "comparison hand");
        b.widget_info(|| {
            WidgetInfo::labeled(Role::Button, b.enabled(), format!("Compare hand {name}"))
        });
        let hot = b.hovered() || b.has_focus();
        row.painter()
            .rect_filled(r, 7, if hot { LINE } else { rgb(34, 44, 60) });
        label(
            row,
            r.left_center() + vec2(10., 0.),
            name,
            15. * scale,
            TEXT,
        );
        let end = r.right_center() - vec2(15., 2.);
        row.painter().add(Shape::convex_polygon(
            vec![end - vec2(5., 0.), end + vec2(5., 0.), end + vec2(0., 6.)],
            MUTED,
            Stroke::NONE,
        ));
        if b.has_focus() {
            outline(row, r, 7, TEXT);
        }
        let escape = self.opened.is_some() && row.input(|i| i.key_pressed(Key::Escape));
        let popup = Popup::menu(&b)
            .align(eframe::egui::emath::RectAlign::BOTTOM_END)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .width(376.)
            .frame(
                Frame::popup(row.style())
                    .fill(PANEL)
                    .inner_margin(12)
                    .corner_radius(14),
            )
            .show(|ui| {
                let opened =
                    !ui.is_sizing_pass() && self.opened.replace(decision) != Some(decision);
                if opened {
                    self.text.clear();
                    self.cursor = *selected;
                }
                if let Some(next) = self.pick(ui, combos, *selected, opened, scale) {
                    *selected = next;
                    self.opened = None;
                    ui.close();
                    b.request_focus();
                    ui.ctx().request_discard("Change comparison hand");
                }
            });
        if escape {
            b.request_focus();
        }
        if popup.is_none() || escape {
            self.opened = None;
        }
    }

    fn pick(
        &mut self,
        ui: &mut Ui,
        combos: &[ComboReport],
        selected: usize,
        opened: bool,
        scale: f32,
    ) -> Option<usize> {
        let (_, body) = ui.allocate_space(vec2(352., 38.));
        let x = body.left();
        let y = body.top();
        let input = rect(x, y, body.width() - 82., 38.);
        let edit_id = ui.make_persistent_id("search hands");
        let mut choose = false;
        let mut step = 0;
        if opened {
            TextEdit::store_state(ui.ctx(), edit_id, Default::default());
            ui.memory_mut(|m| m.request_focus(edit_id));
        } else if ui.memory(|m| m.has_focus(edit_id)) {
            choose = selection_key(ui, Key::Enter);
            if selection_key(ui, Key::ArrowUp) {
                step = -1;
            }
            if selection_key(ui, Key::ArrowDown) {
                step = 1;
            }
        }
        ui.painter().rect_filled(input, 8, WELL);
        let field = ui.put(
            input.shrink2(vec2(8., 4.)),
            TextEdit::singleline(&mut self.text)
                .id(edit_id)
                .hint_text("Find A, AKs or AdKd")
                .char_limit(16)
                .font(FontId::proportional(15. * scale))
                .frame(Frame::NONE)
                .margin(0)
                .align(Align2::LEFT_CENTER),
        );
        ui.ctx().accesskit_node_builder(field.id, |n| {
            n.set_label("Find a hand by rank, class or cards")
        });
        if opened {
            field.request_focus();
        }
        outline(ui, input, 8, if field.has_focus() { MINT } else { LINE });
        if control(
            ui,
            rect(input.right() + 8., y, 74., 38.),
            "Clear",
            None,
            scale,
        ) {
            self.text.clear();
            self.cursor = selected;
            field.request_focus();
            ui.ctx().request_discard("Show all hands");
        } else if field.changed() {
            self.cursor = 0;
        }

        let query = HandQuery::new(&self.text);
        let rows = combos
            .iter()
            .enumerate()
            .filter_map(|(i, h)| query.matches(&h.cards).then_some(i))
            .collect::<Vec<_>>();
        let count = rows.len();
        if count == 0 {
            ui.expand_to_include_rect(rect(x, y, 352., 158.));
            note(
                ui,
                rect(x + 8., y + 73., 336., 120.),
                "No matching hand here. Try a rank like A or a class like AKs.",
                16. * scale,
                MUTED,
            );
            return None;
        }
        self.cursor = self.cursor.saturating_add_signed(step).min(count - 1);
        if choose {
            return Some(rows[self.cursor]);
        }
        let start = self.cursor / PAGE * PAGE;
        let end = (start + PAGE).min(count);
        let summary = if count == 1 {
            "1 hand".into()
        } else {
            format!("{}–{end} of {count} hands", start + 1)
        };
        readout(ui, rect(x, y + 47., 352., 25.), "match count", || {
            summary.clone()
        });
        label(ui, pos2(x + 2., y + 59.), summary, 14. * scale, MUTED);
        right(
            ui,
            pos2(body.right() - 2., y + 59.),
            "Enter to select",
            14. * scale,
            MUTED,
        );
        for (i, &index) in rows[start..end].iter().enumerate() {
            let r = rect(
                x + (i % 2) as f32 * 180.,
                y + 81. + (i / 2) as f32 * 51.,
                172.,
                45.,
            );
            if entry(
                ui,
                r,
                &combos[index].cards,
                index == selected,
                field.has_focus() && self.cursor == start + i,
                scale,
            ) {
                return Some(index);
            }
        }
        let footer = y + 87. + (end - start).div_ceil(2) as f32 * 51.;
        ui.expand_to_include_rect(rect(
            x,
            y,
            352.,
            footer - y + if count > PAGE { 36. } else { 0. },
        ));
        if start > 0
            && control(
                ui,
                rect(x, footer, 148., 36.),
                "Previous hands",
                None,
                scale,
            )
        {
            self.cursor = start - PAGE;
            field.request_focus();
            ui.ctx().request_discard("Previous hands");
        }
        if end < count
            && control(
                ui,
                rect(body.right() - 148., footer, 148., 36.),
                "Next hands",
                None,
                scale,
            )
        {
            self.cursor = end;
            field.request_focus();
            ui.ctx().request_discard("Next hands");
        }
        None
    }
}

fn entry(ui: &Ui, r: Rect, name: &str, active: bool, cursor: bool, scale: f32) -> bool {
    let b = hit(ui, r, ("select combo", name));
    let response = b.hovered() || b.has_focus();
    ui.painter().rect_filled(
        r,
        8,
        if active {
            rgb(26, 67, 68)
        } else if response {
            LINE
        } else {
            WELL
        },
    );
    if cursor || b.has_focus() {
        outline(ui, r, 8, TEXT);
    }
    if let Some((first, second)) = name.split_at_checked(2)
        && let (Ok(a), Ok(b_card)) = (parse_card(first), parse_card(second))
    {
        let cards = [a, b_card];
        b.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!(
                    "Compare {name}, {}{}",
                    card_names(&cards),
                    if active { ", selected" } else { "" }
                ),
            )
        });
        for (i, c) in cards.into_iter().enumerate() {
            card(
                ui,
                rect(r.left() + 9. + i as f32 * 30., r.top() + 5., 26., 34.),
                c,
            );
        }
    }
    heading(
        ui,
        r.left_center() + vec2(81., 0.),
        name,
        16. * scale,
        if active { MINT } else { TEXT },
    );
    b.clicked()
}
