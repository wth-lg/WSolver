use super::{Book, Entry, Row, preview};
use crate::desktop::{paint::*, store::drills::NAME_LIMIT};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Rename,
    Copy,
    Delete,
}

pub(super) struct Editor {
    item: Entry,
    row: Row,
    change: Change,
    input: String,
    focus: bool,
    error: Option<String>,
}

impl Editor {
    pub fn actions(ui: &Ui, area: Rect, entry: &Entry, row: &Row) -> Option<Self> {
        let w = (area.width() - 16.) / 3.;
        for (i, (title, change)) in [
            ("Rename", Change::Rename),
            ("Duplicate", Change::Copy),
            ("Delete…", Change::Delete),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(
                area.left() + (w + 8.) * i as f32,
                area.bottom() - 41.,
                w,
                41.,
            );
            if button(ui, r, title, None) {
                ui.ctx().request_discard("Manage saved drill");
                return Some(Self {
                    item: entry.clone(),
                    row: row.clone(),
                    change,
                    input: String::new(),
                    focus: true,
                    error: None,
                });
            }
        }
        None
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, book: &mut Book) -> bool {
        let r = Rect::from_center_size(r.center(), r.size().min(vec2(1100., 519.)));
        let left = r.with_max_x(r.center().x - 8.);
        let right = r.with_min_x(r.center().x + 8.);
        panel(ui, left);
        panel(ui, right);
        preview(ui, left.shrink(25.), &self.item, &self.row);
        let b = right.shrink(25.);
        let (title, tip, action) = match self.change {
            Change::Rename => (
                "Rename drill",
                "Choose a new name. The cards, betting line and first answers stay the same.",
                "Apply name",
            ),
            Change::Copy => (
                "Make a copy",
                "The copy includes the same first answers. Your original stays here.",
                "Save new copy",
            ),
            Change::Delete => (
                "Delete this drill?",
                "This removes the drill and its first answers from this Mac. You can’t undo this.",
                "Delete permanently",
            ),
        };
        let remove = self.change == Change::Delete;
        heading(ui, b.left_top() + vec2(0., 14.), title, 22., TEXT);
        paragraph(ui, b.with_min_y(b.top() + 55.), tip, MUTED);
        readout(ui, b.with_max_y(b.top() + 135.), "edit drill", || {
            format!("{title}. {tip}")
        });
        let mut enter = false;
        if !remove {
            let field = rect(b.left(), b.top() + 148., b.width(), 44.);
            ui.painter().rect_filled(field, 8, WELL);
            let edit = ui.put(
                field.shrink2(vec2(12., 6.)),
                TextEdit::singleline(&mut self.input)
                    .frame(Frame::NONE)
                    .hint_text("Choose a name")
                    .char_limit(NAME_LIMIT)
                    .font(FontId::proportional(17.))
                    .desired_width(f32::INFINITY),
            );
            edit.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Drill name"));
            if std::mem::take(&mut self.focus) {
                edit.request_focus()
            }
            outline(ui, field, 8, if edit.has_focus() { MINT } else { LINE });
            if edit.changed() {
                self.error = None;
            }
            enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        }
        let buttons = b.with_min_y(b.bottom() - 44.);
        if button(ui, buttons.with_max_x(b.left() + 134.), "Cancel", None)
            || ui.is_enabled()
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return true;
        }
        if button(
            ui,
            buttons.with_min_x(b.left() + 144.),
            action,
            Some(if remove { CORAL } else { MINT }),
        ) || enter
        {
            let result = match self.change {
                Change::Rename => book.rename(&self.item, &self.input),
                Change::Copy => book.create(&self.input, &self.item.exercise),
                Change::Delete => book.delete(&self.item),
            };
            match result {
                Ok(()) => return true,
                Err(e) => {
                    self.error = Some(e);
                    self.focus = true;
                }
            }
        }
        if let Some(e) = &self.error {
            let area = b.with_min_y(b.top() + 220.).with_max_y(buttons.top() - 16.);
            paragraph(ui, area, e, CORAL);
            readout(ui, area, "change failed", || e.clone());
        }
        false
    }
}
