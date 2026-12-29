use super::*;

#[derive(Default)]
pub(super) struct Rename {
    name: String,
    tag: String,
    focus: bool,
    error: Option<String>,
}

impl From<&Entry> for Rename {
    fn from(entry: &Entry) -> Self {
        Self {
            name: entry.name.clone(),
            tag: entry.tag.clone(),
            focus: true,
            error: None,
        }
    }
}

impl Browser {
    pub(super) fn manage(&mut self, ui: &mut Ui, index: usize) -> Result<Action, String> {
        let book = self.book.as_mut().expect("selected book");
        let entry = &book.entries()[index];
        let deleting = self.page == Page::Remove(index);
        let (_, r) = ui.allocate_space(vec2(566., 358.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        let title = if deleting {
            "Remove this setup?"
        } else {
            "Manage setup"
        };
        heading(ui, at(0., 16.), title, 23., TEXT);
        board(ui, at(0., 61.), entry, 34.);
        if deleting {
            let tag = if entry.tag.is_empty() {
                "Saved on this Mac"
            } else {
                &entry.tag
            };
            text(ui, area(207., 52., 359., 30.), tag, 16., TEXT);
        } else {
            text(ui, area(207., 52., 359., 30.), &entry.name, 18., TEXT);
        }
        let g = &entry.recipe;
        text(
            ui,
            area(207., 84., 359., 27.),
            &format!(
                "Pot {}   ·   Stacks {} / {}",
                g.pot, g.stacks[0], g.stacks[1]
            ),
            15.,
            MUTED,
        );
        if deleting {
            let selected = format!("Remove “{}” from this Mac?", entry.name);
            let name = area(0., 140., 566., 55.);
            paragraph(ui, name, &selected, TEXT);
            readout(ui, name, "selected setup", || selected.clone());
            let warning = "You can’t undo this. The game in the editor, your last result and other saved setups will stay as they are.";
            let bounds = area(0., 207., 566., 80.);
            paragraph(ui, bounds, warning, GOLD);
            readout(ui, bounds, "remove setup", || warning.to_owned());
            if button(ui, area(0., 318., 132., 40.), "Keep setup", None) {
                ui.close();
                return Ok(Action::Stay);
            }
            if button(ui, area(404., 318., 162., 40.), "Remove setup", Some(CORAL))
                && !repeating(ui)
                && !ui.input(|i| i.key_pressed(Key::Escape))
            {
                book.remove(index)?;
                self.message = Some(("Setup removed. Your editor is unchanged.".into(), MINT));
                self.page = Page::List;
            }
            return Ok(Action::Stay);
        }

        let edit = &mut self.rename;
        label(
            ui,
            at(0., 146.),
            format!("Name  ·  up to {NAME} characters"),
            14.,
            MUTED,
        );
        label(
            ui,
            at(354., 146.),
            format!("Tag  ·  optional, up to {TAG}"),
            14.,
            MUTED,
        );
        let name = ui.make_persistent_id("New name");
        let tag = ui.make_persistent_id("New tag");
        if edit.focus {
            for id in [name, tag] {
                TextEdit::store_state(ui.ctx(), id, Default::default());
            }
        }
        let entering = ui.memory(|m| m.has_focus(name) || m.has_focus(tag));
        let typed = fields::input(
            ui,
            area(0., 165., 336., 38.),
            "New name",
            &mut edit.name,
            false,
        ) | fields::input(
            ui,
            area(354., 165., 212., 38.),
            "New tag",
            &mut edit.tag,
            false,
        );
        for (id, field) in [(name, "New name"), (tag, "New tag")] {
            ui.ctx().accesskit_node_builder(id, |n| n.set_label(field));
        }
        if std::mem::take(&mut edit.focus) {
            ui.memory_mut(|m| m.request_focus(name));
        }
        if typed {
            edit.error = None;
        }
        let (message, color) = edit.error.as_deref().map(|s| (s, CORAL)).unwrap_or((
            "Only the name and tag will change. This keeps the original ranges and settings.",
            MUTED,
        ));
        let bounds = area(0., 229., 566., 62.);
        paragraph(ui, bounds, message, color);
        readout(ui, bounds, "edit labels", || message.to_string());
        if button(ui, area(0., 318., 113., 40.), "Remove…", None) && !repeating(ui) {
            self.page = Page::Remove(index);
        }
        if button(ui, area(274., 318., 116., 40.), "Cancel", None) {
            ui.close();
        }
        if (button(ui, area(404., 318., 162., 40.), "Save changes", Some(MINT))
            || entering && ui.input(|i| i.key_pressed(Key::Enter)))
            && !repeating(ui)
        {
            let (name, tag) = (edit.name.trim(), edit.tag.trim());
            if name == entry.name && tag == entry.tag {
                self.page = Page::List;
            } else if let Err(e) = book.rename(index, name, tag) {
                edit.error = Some(e);
            } else {
                self.message = Some((
                    "Name and tag saved. The original game is unchanged.".into(),
                    MINT,
                ));
                self.page = Page::List;
            }
        }
        Ok(Action::Stay)
    }
}
