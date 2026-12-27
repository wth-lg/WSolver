//! Working marks belong to the loaded list. Source row indices distinguish even identical hand IDs.
use super::*;
use std::collections::HashMap;

pub(super) const NOTE: usize = 240;
pub(super) const NAME: usize = 18;
pub(super) const TAG_LIMIT: usize = 8; // Two presets and six custom tags fit at the minimum height.
const FULL: &str = "Six custom tags in use. Remove one from its last hand first.";
pub(super) const COLORS: [(Color32, &str); 4] = [
    (BLUE, "Blue"),
    (MINT, "Mint"),
    (GOLD, "Gold"),
    (CORAL, "Coral"),
];

#[derive(Clone, PartialEq)]
pub(super) struct Tag {
    pub name: String,
    pub color: Color32,
}

pub(super) fn presets() -> Vec<Tag> {
    vec![
        Tag {
            name: "Revisit".into(),
            color: GOLD,
        },
        Tag {
            name: "Bluff catcher".into(),
            color: BLUE,
        },
    ]
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct Mark {
    pub note: String,
    pub tags: Vec<Tag>,
}

#[derive(Default)]
pub(super) struct Book {
    pub rows: HashMap<usize, Mark>,
    pub tags: Vec<Tag>,
}

impl Book {
    fn apply(&mut self, mut edit: Editor) {
        edit.mark.note = edit.mark.note.trim().to_owned();
        if edit.mark == Mark::default() {
            self.rows.remove(&edit.index);
        } else {
            self.rows.insert(edit.index, edit.mark);
        }
        self.tags = edit
            .choices
            .into_iter()
            .filter(|t| self.rows.values().any(|m| m.tags.contains(t)))
            .collect();
    }
}

impl Mark {
    pub fn bookmark(&self, ui: &Ui, pos: Pos2) {
        let color = self.tags.first().map_or(MUTED, |t| t.color);
        let painter = ui.painter();
        painter.rect_filled(Rect::from_min_size(pos, vec2(11., 15.)), 2, color);
        painter.add(Shape::convex_polygon(
            vec![
                pos + vec2(0., 15.),
                pos + vec2(5.5, 11.),
                pos + vec2(11., 15.),
            ],
            WELL,
            Stroke::NONE,
        ));
    }
}

pub(super) struct Editor {
    index: usize,
    mark: Mark,
    choices: Vec<Tag>,
    name: String,
    editing: Option<usize>,
    color: Color32,
    message: Option<&'static str>,
    discard: bool,
}

impl Table {
    pub(super) fn notes_button(&mut self, ui: &Ui, r: Rect) {
        let book = &self.filter.marks;
        let mark = book.rows.get(&self.selected);
        if button(ui, r, "Notes & tags", mark.map(|_| MINT)) {
            let mut choices = presets();
            for tag in &book.tags {
                if !choices.contains(tag) {
                    choices.push(tag.clone());
                }
            }
            self.editor = Some(Editor {
                index: self.selected,
                mark: mark.cloned().unwrap_or_default(),
                choices,
                name: String::new(),
                editing: None,
                color: MINT,
                message: None,
                discard: false,
            });
        }
    }

    pub(super) fn edit_notes(&mut self, ctx: &Context) {
        let Some(mut edit) = self.editor.take() else {
            return;
        };
        let record = &self.hands[edit.index];
        if ctx.input(|i| !i.raw.dropped_files.is_empty()) {
            edit.message = Some("Finish editing first, then drop the file again.");
        }
        let modal = Modal::new(Id::unique("review notes"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ctx, |ui| edit.draw(ui, record, &self.filter.marks));
        let close = modal.should_close();
        let dirty = !edit.name.is_empty()
            || self
                .filter
                .marks
                .rows
                .get(&edit.index)
                .map_or_else(|| edit.mark != Mark::default(), |mark| mark != &edit.mark);
        match modal.inner {
            Some(true) => {
                self.filter.marks.apply(edit);
                if !self.filter.keep_selection(&self.hands, self.selected) {
                    self.first();
                }
            }
            Some(false) => (),
            None if close && !edit.discard && !dirty => (),
            None => {
                if close {
                    edit.discard = !edit.discard;
                }
                self.editor = Some(edit);
                return;
            }
        }
        for id in [Id::unique("review note"), Id::unique("review tag")] {
            TextEdit::store_state(ctx, id, Default::default());
        }
        ctx.request_discard("Return to replay");
    }
}

impl Editor {
    fn add_tag(&mut self, book: &Book) -> bool {
        let name = self.name.trim();
        if name.is_empty() {
            self.message = Some("Enter a tag name first.");
            return false;
        }
        let tag = Tag {
            name: name.into(),
            color: self.color,
        };
        let existing = self
            .choices
            .iter()
            .position(|t| t.name.to_lowercase() == name.to_lowercase());
        if let Some(i) = self.editing {
            let old = &self.choices[i];
            let shared = book
                .rows
                .iter()
                .any(|(&row, m)| row != self.index && m.tags.contains(old));
            if existing.is_some_and(|j| j != i) || (shared && existing.is_some() && old != &tag) {
                self.message =
                    Some("That name is in use. Choose a new name to edit just this hand.");
                return false;
            }
            if shared && existing.is_none() && self.choices.len() == TAG_LIMIT {
                self.message = Some(FULL);
                return false;
            }
            for t in &mut self.mark.tags {
                if t == old {
                    *t = tag.clone();
                }
            }
            if shared && existing.is_none() {
                self.choices.push(tag);
            } else {
                self.choices[i] = tag;
            }
            self.editing = None;
        } else if let Some(i) = existing {
            if !self.mark.tags.contains(&self.choices[i]) {
                self.mark.tags.push(self.choices[i].clone());
            }
        } else if self.choices.len() < TAG_LIMIT {
            self.mark.tags.push(tag.clone());
            self.choices.push(tag);
        } else {
            self.message = Some(FULL);
            return false;
        }
        self.name.clear();
        self.message = None;
        true
    }

    fn draw(&mut self, ui: &mut Ui, record: &Record, book: &Book) -> Option<bool> {
        let rows = self.choices.len().div_ceil(2);
        let (_, r) = ui.allocate_space(vec2(536., 362. + rows as f32 * 42.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 14.), "Notes & tags", 22., TEXT);
        right(
            ui,
            at(536., 15.),
            format!("{}   ·   Line {}", hand_id(record), record.line),
            15.,
            MUTED,
        );
        label(
            ui,
            at(0., 49.),
            "Only in memory. Replacing this list or quitting WSolver clears your marks.",
            14.,
            MUTED,
        );

        heading(ui, at(0., 86.), "Private note", 15., TEXT);
        right(
            ui,
            at(536., 86.),
            format!("{} / {NOTE}", self.mark.note.chars().count()),
            13.,
            MUTED,
        );
        let note = area(0., 103., 536., 78.);
        ui.painter().rect_filled(note, 8, WELL);
        let mut child = ui.new_child(UiBuilder::new().max_rect(note.shrink(8.)));
        child.shrink_clip_rect(note);
        let id = Id::unique("review note");
        self.limit(ui, id, NOTE);
        let focused = ScrollArea::vertical()
            .id_salt("note body")
            .show(&mut child, |ui| {
                let response = ui.add(
                    TextEdit::multiline(&mut self.mark.note)
                        .id(id)
                        .hint_text("What would you like to review?")
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .frame(Frame::NONE)
                        .char_limit(NOTE)
                        .font(FontId::proportional(15.)),
                );
                response.has_focus()
            })
            .inner;
        outline(ui, note, 8, if focused { MINT } else { LINE });

        heading(ui, at(0., 207.), "Study tags", 15., TEXT);
        right(
            ui,
            at(536., 207.),
            "Use Filter to find marked hands.",
            14.,
            MUTED,
        );
        let was_editing = self.editing.is_some();
        self.tag_choices(ui, at(0., 225.));
        let y = 234. + rows as f32 * 42.;
        let id = Id::unique("review tag");
        self.limit(ui, id, NAME);
        let input = area(0., y, 260., 36.);
        ui.painter().rect_filled(input, 8, WELL);
        let field = ui.put(
            input.shrink2(vec2(9., 6.)),
            TextEdit::singleline(&mut self.name)
                .id(id)
                .char_limit(NAME)
                .frame(Frame::NONE)
                .font(FontId::proportional(15.))
                .hint_text("New tag · up to 18 characters"),
        );
        if !was_editing && self.editing.is_some() {
            field.request_focus();
        }
        outline(ui, input, 8, if field.has_focus() { MINT } else { LINE });
        for (i, (color, name)) in COLORS.iter().enumerate() {
            let cell = area(271. + i as f32 * 39., y, 36., 36.);
            let b = hit(ui, cell, ("tag color", i));
            b.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, self.color == *color, name)
            });
            ui.painter().circle_filled(cell.center(), 10., *color);
            if self.color == *color || b.has_focus() || b.hovered() {
                ui.painter()
                    .circle_stroke(cell.center(), 14., Stroke::new(1.5, TEXT));
            }
            if b.on_hover_text(*name).clicked() {
                self.color = *color;
            }
        }
        let action = if self.editing.is_some() {
            "Update"
        } else {
            "Add tag"
        };
        if button(ui, area(436., y, 100., 36.), action, None)
            || field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
        {
            self.add_tag(book);
        }
        if let Some(msg) = self.message {
            label(ui, at(0., y + 58.), msg, 14., GOLD);
        } else if self.editing.is_some() {
            label(
                ui,
                at(0., y + 58.),
                "Edits affect only this hand. Use a new name for a shared tag.",
                14.,
                MUTED,
            );
        } else {
            label(
                ui,
                at(0., y + 58.),
                "Use up to six custom tags per list. Uncheck a tag to remove it here.",
                14.,
                MUTED,
            );
        }
        let bottom = r.height() - 38.;
        if self.discard {
            heading(ui, at(0., bottom + 19.), "Discard these edits?", 16., TEXT);
            if button(
                ui,
                area(258., bottom, 144., 38.),
                "Keep editing",
                Some(MINT),
            ) {
                self.discard = false;
            }
            if button(ui, area(412., bottom, 124., 38.), "Discard", Some(CORAL)) {
                return Some(false);
            }
        } else {
            if button(ui, area(0., bottom, 120., 38.), "Clear marks", None) {
                self.mark = Mark::default();
                self.editing = None;
                self.name.clear();
                self.message = None;
            }
            if button(ui, area(292., bottom, 102., 38.), "Cancel", None) {
                ui.close();
            }
            if button(
                ui,
                area(404., bottom, 132., 38.),
                "Apply to hand",
                Some(MINT),
            ) && (self.editing.is_none() && self.name.trim().is_empty() || self.add_tag(book))
            {
                return Some(true);
            }
        }
        None
    }

    fn tag_choices(&mut self, ui: &mut Ui, start: Pos2) {
        for (i, tag) in self.choices.iter().enumerate() {
            let mut cell = rect(
                start.x + (i % 2) as f32 * 272.,
                start.y + (i / 2) as f32 * 42.,
                264.,
                35.,
            );
            let active = self.mark.tags.contains(tag);
            let editing = self.editing == Some(i);
            if i >= 2 && active && (editing || self.editing.is_none() && self.name.is_empty()) {
                let side = cell.with_min_x(cell.right() - 52.);
                cell.max.x -= 57.;
                let child = ui.new_child(UiBuilder::new().id_salt(("edit tag", i)).max_rect(side));
                if button(&child, side, if editing { "Back" } else { "Edit" }, None) {
                    self.message = None;
                    if editing {
                        self.editing = None;
                        self.name.clear();
                    } else {
                        self.editing = Some(i);
                        self.name.clone_from(&tag.name);
                        self.color = tag.color;
                    }
                }
            }
            let b = hit(ui, cell, ("tag", i));
            b.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, active, &tag.name));
            ui.painter().rect_filled(
                cell,
                8,
                if active {
                    WELL.lerp_to_gamma(tag.color, 0.16)
                } else {
                    WELL
                },
            );
            outline(
                ui,
                cell,
                8,
                if b.hovered() || b.has_focus() {
                    TEXT
                } else if active {
                    tag.color
                } else {
                    LINE
                },
            );
            ui.painter()
                .circle_filled(cell.left_center() + vec2(17., 0.), 5., tag.color);
            fit(ui, cell.shrink2(vec2(31., 0.)), &tag.name, 15., TEXT);
            if active {
                let p = cell.right_center() - vec2(19., 0.);
                ui.painter().add(Shape::line(
                    vec![p + vec2(-6., 0.), p + vec2(-2., 4.), p + vec2(6., -5.)],
                    Stroke::new(2., tag.color),
                ));
            }
            if b.on_hover_text(&tag.name).clicked() && !editing {
                if active {
                    self.mark.tags.retain(|t| t != tag);
                } else {
                    self.mark.tags.push(tag.clone());
                }
            }
        }
    }

    fn limit(&mut self, ui: &Ui, id: Id, max: usize) {
        if ui.memory(|m| m.has_focus(id)) {
            ui.input_mut(|input| {
                input.events.retain(|e| {
                    let (Event::Paste(s) | Event::Text(s)) = e else {
                        return true;
                    };
                    let valid = s.len() <= max * 4
                        && s.chars().count() <= max
                        && (max != NAME || !s.contains(['\r', '\n']));
                    self.message = (!valid).then_some(
                        "Text too long or invalid. Use a short note and a single-line tag.",
                    );
                    valid
                })
            });
        }
    }
}
