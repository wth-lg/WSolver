use super::*;

impl Exercise {
    pub(super) fn reset(&mut self, ui: &Ui) {
        self.score = None;
        self.fields.fill(String::new());
        self.focus = true;
        ui.ctx().request_discard("Clear forecast");
    }

    pub(super) fn edit(&mut self, ui: &mut Ui, r: Rect, node: &Decision, hand: &Hand, id: u64) {
        heading(
            ui,
            r.min + vec2(0., 12.),
            "Split 100% across the actions",
            20.,
            TEXT,
        );
        let help = "Use 0 for never. Return advances, then checks your mix.";
        label(ui, r.min + vec2(0., 42.), help, 15., MUTED);
        readout(ui, r.with_max_y(r.top() + 60.), "forecast prompt", || {
            format!("Split 100% across the actions. {help}")
        });
        let mut enter = None;
        let editor = ui.make_persistent_id(("mix input", id));
        let field_id = |i: usize| editor.with(i);
        if self.focus {
            ui.memory_mut(|m| m.request_focus(field_id(0)));
            self.focus = false;
        }
        let mut list = ui.new_child(
            UiBuilder::new().max_rect(r.with_min_y(r.top() + 70.).with_max_y(r.bottom() - 112.)),
        );
        let mut sum = 0;
        let mut blank = None;
        let mut invalid = None;
        ScrollArea::vertical()
            .id_salt(("forecast", id))
            .show(&mut list, |ui| {
                for (i, field) in self.fields.iter_mut().enumerate() {
                    let (_, row) = ui.allocate_space(vec2(r.width() - 16., 46.));
                    let (name, color) = move_label(&node.actions[i], i);
                    ui.painter().text(
                        row.left_center(),
                        Align2::LEFT_CENTER,
                        &name,
                        fit(ui, &name, 16., 144.),
                        color,
                    );
                    let box_area = rect(row.right() - 137., row.top() + 4., 104., 38.);
                    ui.painter().rect_filled(box_area, 7, WELL);
                    let edit = ui.place(
                        box_area.shrink2(vec2(10., 4.)),
                        TextEdit::singleline(field)
                            .char_limit(7)
                            .id(field_id(i))
                            .frame(Frame::NONE)
                            .margin(0)
                            .align(Align2::RIGHT_CENTER)
                            .font(FontId::proportional(17.)),
                    );
                    ui.ctx().accesskit_node_builder(edit.id, |n| {
                        n.set_label(format!("{name}, predicted percent"))
                    });
                    if edit.gained_focus() {
                        edit.scroll_to_me(None);
                    }
                    if edit.lost_focus()
                        && ui.input(|i| i.key_pressed(Key::Enter))
                        && !repeating(ui)
                    {
                        enter = Some(i + 1);
                    }
                    let bad = if field.trim().is_empty() {
                        blank.get_or_insert(i);
                        false
                    } else if let Some(v) = percent(field) {
                        sum += v;
                        let bar = rect(
                            row.left() + 150.,
                            row.center().y - 3.,
                            row.width() - 310.,
                            6.,
                        );
                        ui.painter().rect_filled(bar, 3, LINE);
                        ui.painter().rect_filled(
                            bar.with_max_x(bar.left() + bar.width() * v as f32 / FULL as f32),
                            3,
                            color,
                        );
                        false
                    } else {
                        invalid.get_or_insert(i);
                        true
                    };
                    outline(
                        ui,
                        box_area,
                        7,
                        if bad {
                            CORAL
                        } else if edit.has_focus() {
                            MINT
                        } else {
                            LINE
                        },
                    );
                    right(ui, row.right_center(), "%", 16., MUTED);
                }
            });
        // Transfer focus after laying out the fields so Return can't exit the next one too.
        let ok = invalid.is_none() && blank.is_none() && sum == FULL;
        if let Some(next) = enter {
            if next < self.fields.len() {
                ui.memory_mut(|m| m.request_focus(field_id(next)));
            } else if !ok {
                let correction = invalid.or(blank).unwrap_or(next - 1);
                ui.memory_mut(|m| m.request_focus(field_id(correction)));
            }
        }
        let y = r.bottom() - 40.;
        let status = if invalid.is_some() {
            "Use 0 to 100 with up to two decimal places.".into()
        } else if sum > FULL {
            format!("Remove {:.2}% to reach 100%.", (sum - FULL) as f64 / 100.)
        } else if blank.is_some() && sum == FULL {
            "Enter 0 in the remaining fields.".into()
        } else if sum < FULL {
            format!("{:.2}% left to assign", (FULL - sum) as f64 / 100.)
        } else {
            "Ready to check".into()
        };
        let text = if invalid.is_some() {
            status
        } else {
            format!("Total  {:.2}%    ·    {status}", sum as f64 / 100.)
        };
        let at = pos2(r.left(), y - 40.);
        label(
            ui,
            at,
            &text,
            15.,
            if ok {
                MINT
            } else if invalid.is_some() || sum > FULL {
                CORAL
            } else {
                TEXT
            },
        );
        announce(
            ui,
            rect(at.x, at.y - 14., r.width(), 28.),
            ("forecast total", id),
            || text.clone(),
        );
        if control_button(ui, rect(r.left(), y, 110., 40.), "Clear", None, id) {
            self.reset(ui);
            return;
        }
        let check = rect(r.right() - 160., y, 160., 40.);
        let check_click = ui
            .add_enabled_ui(ok, |ui| {
                control_button(ui, check, "Check mix", Some(MINT), id)
            })
            .inner;
        if ok && (enter == Some(self.fields.len()) || check_click) {
            self.score = Some(Score::new(
                hand,
                self.fields.iter().map(|v| percent(v).unwrap()).collect(),
            ));
            self.seen = true;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id((id, "Retry mix"))));
            ui.ctx().request_discard("Reveal this hand’s measured mix");
        }
    }
}
