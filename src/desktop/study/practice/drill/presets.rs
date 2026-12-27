use super::{
    disk::{LIMIT, Library, NAME, Preset},
    *,
};

#[derive(Default, Clone, Copy)]
enum Page {
    #[default]
    Setup,
    List,
    Update(usize),
    Delete(usize),
}

#[derive(Default)]
pub(super) struct Presets {
    library: Option<Library>,
    selected: Option<usize>,
    name: String,
    page: Page,
    message: Option<(&'static str, Color32)>,
}

impl Focus {
    fn summary(self) -> String {
        let scope = if self.current {
            "This decision"
        } else {
            "Whole street"
        };
        let seat = match self.seat {
            Some(0) => "Out of position",
            Some(_) => "In position",
            None => "Either seat",
        };
        let action = match self.facing {
            Some(true) => "Facing a bet",
            Some(false) => "Free to check",
            None => "Any action",
        };
        format!(
            "{scope}  ·  {seat}  ·  {action}  ·  {} questions",
            self.size
        )
    }
}

impl Presets {
    pub(super) fn height(&self) -> f32 {
        match self.page {
            Page::Setup | Page::List => 486.,
            Page::Update(_) => 278.,
            Page::Delete(_) => 246.,
        }
    }

    pub(super) fn reload(&mut self) {
        self.selected = None;
        match Library::load() {
            Ok(library) => {
                self.library = Some(library);
                self.message = None;
            }
            Err(error) => {
                self.library = None;
                self.message = Some((error, GOLD));
            }
        }
    }

    fn save(&mut self, focus: Focus) {
        let Some(library) = &mut self.library else {
            return;
        };
        let mut rows = library.rows.clone();
        let (next, note) = match self.page {
            Page::Delete(i) => {
                rows.remove(i);
                (Page::List, "Preset deleted.")
            }
            Page::Update(i) => {
                rows[i].focus = focus;
                (Page::Setup, "Preset updated on this Mac.")
            }
            Page::Setup => {
                rows.insert(
                    0,
                    Preset {
                        name: self.name.clone(),
                        focus,
                    },
                );
                (
                    Page::Setup,
                    "Preset saved on this Mac. Change the name to save a copy.",
                )
            }
            Page::List => return,
        };
        // Removing a different row can move the current selection.
        let selected = self.selected.map(|i| &library.rows[i].name);
        let keep = selected.and_then(|name| rows.iter().position(|r| &r.name == name));
        let deleting_loaded = keep.is_none() && selected == Some(&self.name);
        if let Err(error) = library.save(rows) {
            self.message = Some((error, GOLD));
            self.back();
            return;
        }
        if deleting_loaded {
            self.name.clear();
        }
        self.selected = if matches!(self.page, Page::Setup) {
            Some(0)
        } else {
            keep
        };
        self.page = next;
        self.message = Some((note, MINT));
    }

    pub(super) fn back(&mut self) -> bool {
        self.page = match self.page {
            Page::Delete(_) => Page::List,
            Page::List | Page::Update(_) => Page::Setup,
            Page::Setup => return false,
        };
        true
    }

    pub(super) fn editor(&mut self, ui: &mut Ui, r: Rect, focus: Focus, changed: bool) {
        if button(
            ui,
            rect(r.right() - 150., r.top(), 150., 34.),
            "Saved presets",
            None,
        ) {
            self.page = Page::List;
            if self.library.is_some() {
                self.message = None;
            }
        }
        let y = r.top() + 358.;
        ui.painter()
            .hline(r.x_range(), y - 18., Stroke::new(1., LINE));
        heading(ui, pos2(r.left(), y + 18.), "Preset name", 15., TEXT);
        let field = rect(r.left() + 118., y, r.width() - 276., 36.);
        ui.painter().rect_filled(field, 8, WELL);
        let edit = ui.put(
            field.shrink2(vec2(10., 4.)),
            TextEdit::singleline(&mut self.name)
                .id(ui.make_persistent_id("drill name"))
                .frame(Frame::NONE)
                .margin(0)
                .font(FontId::proportional(15.))
                .hint_text("e.g. Calling the river")
                // Leave room to detect and reject an overlong paste.
                .char_limit(NAME + 1)
                .align(Align2::LEFT_CENTER),
        );
        outline(ui, field, 8, if edit.has_focus() { MINT } else { LINE });
        if (edit.changed() || changed) && self.library.is_some() {
            self.message = None;
        }
        let action = rect(r.right() - 150., y, 150., 36.);
        if let Some(library) = &self.library {
            let update = self.selected.filter(|&i| library.rows[i].name == self.name);
            let title = if update.is_some() {
                "Update preset"
            } else if self.selected.is_some() {
                "Save a copy"
            } else {
                "Save preset"
            };
            if update.is_some_and(|i| library.rows[i].focus == focus) {
                right(ui, action.right_center(), "Saved on this Mac", 14., MINT);
            } else if button(ui, action, title, None) && !repeating(ui) {
                if let Some(i) = update {
                    self.page = Page::Update(i);
                } else {
                    self.save(focus);
                }
            }
        } else if button(ui, action, "Reload", None) {
            self.reload();
        }
        let hint = if self.selected.is_some() {
            "Edit the settings to update this preset or change the name to save a copy."
        } else {
            "Optional. Save only the name and these four settings on this Mac."
        };
        let (text, color) = self.message.unwrap_or((hint, MUTED));
        label(ui, pos2(r.left(), y + 58.), text, 14., color);
    }

    pub(super) fn overlay(&mut self, ui: &mut Ui, r: Rect, focus: &mut Focus) -> bool {
        match self.page {
            Page::Setup => return false,
            Page::List => self.list(ui, r, focus),
            Page::Delete(i) | Page::Update(i) => {
                let delete = matches!(self.page, Page::Delete(_));
                let saved = &self
                    .library
                    .as_ref()
                    .expect("selected from the open list")
                    .rows[i];
                let at = |y| r.min + vec2(0., y);
                heading(
                    ui,
                    at(16.),
                    if delete {
                        "Delete preset?"
                    } else {
                        "Update preset?"
                    },
                    25.,
                    TEXT,
                );
                ui.painter().text(
                    at(75.),
                    Align2::LEFT_CENTER,
                    &saved.name,
                    fit(ui, &saved.name, 18., r.width()),
                    MINT,
                );
                label(ui, at(109.), saved.focus.summary(), 15., TEXT);
                if delete {
                    label(
                        ui,
                        at(164.),
                        "Remove these saved settings from this Mac? Practice history stays intact.",
                        14.,
                        MUTED,
                    );
                } else {
                    heading(ui, at(161.), "Replace with", 15., MUTED);
                    label(ui, at(193.), focus.summary(), 15., TEXT);
                }
                if button(
                    ui,
                    rect(r.left(), r.bottom() - 38., 120., 38.),
                    "Cancel",
                    None,
                ) {
                    self.back();
                }
                if button(
                    ui,
                    rect(r.right() - 150., r.bottom() - 38., 150., 38.),
                    if delete { "Delete preset" } else { "Replace" },
                    Some(if delete { CORAL } else { MINT }),
                ) && !repeating(ui)
                {
                    self.save(*focus);
                }
            }
        }
        true
    }

    fn list(&mut self, ui: &mut Ui, r: Rect, focus: &mut Focus) {
        heading(ui, r.min + vec2(0., 15.), "Saved presets", 25., TEXT);
        label(
            ui,
            r.min + vec2(0., 49.),
            "Load settings into this solve. You can adjust them before starting.",
            14.,
            MUTED,
        );
        let bottom = r.bottom() - 38.;
        if button(ui, rect(r.left(), bottom, 120., 38.), "Back", None) {
            self.back();
        }
        if button(
            ui,
            rect(r.right() - 120., bottom, 120., 38.),
            "Reload",
            None,
        ) {
            self.reload();
        }
        if let Some((text, color)) = self.message {
            label(ui, pos2(r.left(), bottom - 26.), text, 14., color);
        }
        let Some(library) = &self.library else {
            return;
        };
        let rows = &library.rows;
        right(
            ui,
            r.right_top() + vec2(0., 15.),
            format!("{} of {LIMIT} on this Mac", rows.len()),
            14.,
            MUTED,
        );
        if rows.is_empty() {
            heading(
                ui,
                r.min + vec2(0., 180.),
                "No saved presets yet",
                19.,
                TEXT,
            );
            label(
                ui,
                r.min + vec2(0., 214.),
                "Go back, name your settings and choose Save preset.",
                15.,
                MUTED,
            );
        }
        let mut list = ui.new_child(
            UiBuilder::new().max_rect(r.with_min_y(r.top() + 74.).with_max_y(bottom - 49.)),
        );
        ScrollArea::vertical()
            .id_salt("saved drills")
            .show(&mut list, |ui| {
                for (i, row) in rows.iter().enumerate() {
                    let (_, item) = ui.allocate_space(vec2(r.width() - 14., 66.));
                    let row_ui = ui.new_child(UiBuilder::new().id_salt(i).max_rect(item));
                    ui.painter().rect_filled(item, 9, WELL);
                    let origin = item.min + vec2(12., 19.);
                    ui.painter().text(
                        origin,
                        Align2::LEFT_CENTER,
                        &row.name,
                        fit(ui, &row.name, 16., item.width() - 180.),
                        TEXT,
                    );
                    label(ui, origin + vec2(0., 27.), row.focus.summary(), 13., MUTED);
                    if button(
                        &row_ui,
                        rect(item.right() - 152., item.top() + 8., 64., 32.),
                        "Load",
                        Some(MINT),
                    ) {
                        self.name = row.name.clone();
                        self.selected = Some(i);
                        *focus = row.focus;
                        self.message = None;
                        self.page = Page::Setup;
                    }
                    if button(
                        &row_ui,
                        rect(item.right() - 80., item.top() + 8., 70., 32.),
                        "Delete",
                        None,
                    ) {
                        self.page = Page::Delete(i);
                    }
                }
            });
    }
}
