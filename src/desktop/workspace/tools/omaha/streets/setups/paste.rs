use super::*;

#[derive(Default)]
pub(super) struct Import {
    text: String,
    checked: Option<Box<Entry>>,
    name: String,
    tag: String,
    focus: bool,
    error: Option<String>,
}

impl Import {
    pub fn new() -> Self {
        Self {
            focus: true,
            ..Self::default()
        }
    }

    fn fresh(&mut self, ui: &Ui, first: &str, fields: &[&str]) {
        if std::mem::take(&mut self.focus) {
            for field in fields {
                TextEdit::store_state(ui.ctx(), ui.make_persistent_id(field), Default::default());
            }
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(first)));
        }
    }

    fn feedback(&self, ui: &Ui, r: Rect, note: &str) {
        let (line, color) = self
            .error
            .as_deref()
            .map(|s| (s, CORAL))
            .unwrap_or((note, GOLD));
        paragraph(ui, r, line, color);
        readout(ui, r, "import note", || line.to_owned());
    }

    fn input(&mut self, ui: &mut Ui) {
        let (_, r) = ui.allocate_space(vec2(660., 398.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 16.), "Paste one Omaha setup", 23., TEXT);
        let note = "Use Copy setup on a saved game, then paste its text here with Command-V. Check the board and betting sizes before adding a new copy.";
        let info = area(0., 51., 660., 52.);
        paragraph(ui, info, note, TEXT);
        readout(ui, info, "paste help", || note.to_owned());
        let field = "Setup text";
        self.fresh(ui, field, &[field]);
        if fields::input(ui, area(0., 110., 660., 164.), field, &mut self.text, true) {
            self.error = None;
        }
        ui.ctx()
            .accesskit_node_builder(ui.make_persistent_id(field), |n| n.set_label(field));
        let help =
            "Up to 32 KiB. Checking only previews the settings. Your game stays in the editor.";
        self.feedback(ui, area(0., 294., 660., 55.), help);
        if button(ui, area(0., 358., 116., 40.), "Cancel", None) {
            ui.close();
        } else if button(ui, area(494., 358., 166., 40.), "Check setup", Some(MINT))
            && !repeating(ui)
        {
            match Entry::from_copy(&self.text) {
                Ok(entry) => {
                    self.error = None;
                    self.name = entry.name.clone();
                    self.tag = entry.tag.clone();
                    self.checked = Some(Box::new(entry));
                    self.focus = true;
                    ui.ctx().request_discard("Check the pasted Omaha setup");
                }
                Err(e) => self.error = Some(e),
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, book: &mut Book) -> bool {
        if self.checked.is_none() {
            self.input(ui);
            return false;
        }
        let (_, r) = ui.allocate_space(vec2(660., 548.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 16.), "Add this setup?", 23., TEXT);
        let name = "Save as";
        let tag = "Imported tag";
        self.fresh(ui, name, &[name, tag]);
        let entry = self.checked.as_ref().expect("checked setup");
        preview::details(ui, at(0., 38.), entry);
        label(
            ui,
            at(0., 372.),
            format!("Save as  ·  up to {NAME} characters"),
            14.,
            MUTED,
        );
        label(
            ui,
            at(413., 372.),
            format!("Tag  ·  optional, up to {TAG}"),
            14.,
            MUTED,
        );
        let changed = fields::input(ui, area(0., 390., 392., 38.), name, &mut self.name, false)
            | fields::input(ui, area(413., 390., 247., 38.), tag, &mut self.tag, false);
        for field in [name, tag] {
            ui.ctx()
                .accesskit_node_builder(ui.make_persistent_id(field), |n| n.set_label(field));
        }
        if changed {
            self.error = None;
        }
        if button(ui, area(0., 508., 116., 40.), "Cancel", None) {
            ui.close();
            return false;
        }
        if button(ui, area(494., 508., 166., 40.), "Add setup", Some(MINT))
            && !repeating(ui)
            && !ui.input(|i| i.key_pressed(Key::Escape))
        {
            let save = entry
                .recipe
                .draft()
                .and_then(|draft| book.save(self.name.trim(), self.tag.trim(), &draft));
            match save {
                Ok(()) => return true,
                Err(e) => self.error = Some(e),
            }
        }
        let note = if entry.recipe.version() == 4 {
            super::RESOURCE_NOTICE
        } else if entry.recipe.version() == 3 {
            super::FORECAST_NOTICE
        } else {
            "Stores the setup and both ranges unencrypted on this Mac. You can open it later. Your current game stays in the editor."
        };
        self.feedback(ui, area(0., 449., 660., 51.), note);
        false
    }
}
