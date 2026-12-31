use super::{Book, key, named_input};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(crate) struct Editor {
    name: String,
    confirm: bool,
    error: Option<String>,
}

impl Editor {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            confirm: false,
            error: None,
        }
    }

    pub fn show<T: super::book::Item>(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        r: Rect,
        book: &mut Book<T>,
        i: usize,
    ) -> bool {
        let at = |y| r.min + vec2(0., y);
        let band = |y, z| r.with_min_y(at(y).y).with_max_y(at(z).y);
        heading(ui, head.left_center(), "Manage a saved decision", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 174.),
            "Back to review",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        heading(
            ui,
            at(13.),
            if self.confirm {
                "Remove this setup?"
            } else {
                "Rename this setup"
            },
            19.,
            TEXT,
        );
        let name = &book.entries[i].name;
        paragraph(ui, band(43., 132.), name, MINT);
        readout(ui, band(43., 132.), "saved name", || {
            format!("Saved as {name}")
        });
        let action = r.with_min_y(r.bottom() - 42.);
        let result = if self.confirm {
            let note = "This removes the saved setup from this Mac. Your current table and other setups stay as they are. This cannot be undone.";
            paragraph(ui, band(140., 268.), note, TEXT);
            readout(ui, band(140., 268.), "confirm removal", || note.into());
            if button(
                ui,
                action.with_max_x(r.center().x - 5.),
                "Keep setup",
                Some(MINT),
            ) {
                self.confirm = false;
                self.error = None;
                ui.ctx().request_discard("Keep saved decision");
                return false;
            }
            button(
                ui,
                action.with_min_x(r.center().x + 5.),
                "Confirm removal",
                Some(CORAL),
            )
            .then(|| book.remove(i))
        } else {
            label(
                ui,
                at(150.),
                "New name   ·   Up to 32 characters",
                15.,
                MUTED,
            );
            if named_input(
                ui,
                band(173., 215.),
                T::FILE.folder,
                "New setup name",
                &mut self.name,
                false,
            ) {
                self.error = None;
            }
            if button(ui, action, "Remove setup", None) {
                self.confirm = true;
                self.error = None;
                ui.ctx().request_discard("Confirm setup removal");
                return false;
            }
            button(ui, band(227., 267.), "Save name", Some(MINT))
                .then(|| book.rename(i, &self.name))
        };
        match result {
            Some(Ok(())) => return true,
            Some(Err(e)) => self.error = Some(e),
            None => {}
        }
        if let Some(e) = &self.error {
            let msg = band(285., r.height() - 58.);
            paragraph(ui, msg, e, CORAL);
            readout(ui, msg, "manage status", || e.clone());
        }
        false
    }
}
