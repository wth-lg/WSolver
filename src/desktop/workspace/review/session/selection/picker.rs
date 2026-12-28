//! Read-only view inside Add matches. The saved pair becomes a draft before any requests exist.
use super::*;

pub(super) struct Picker {
    library: Result<models::Library, &'static str>,
    selected: Option<usize>,
}

impl Picker {
    pub(super) fn new() -> Self {
        Self {
            library: models::Library::load(),
            selected: None,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        p: Pos2,
        street: Street,
        ranges: &[String; 2],
    ) -> Option<(models::Pair, models::Library)> {
        let at = |x, y| p + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 16.), "Saved ranges", 24., TEXT);
        label(
            ui,
            at(0., 52.),
            format!("Add matches   /   {street:?}    ·    Preview a pair before adding decisions."),
            14.,
            MUTED,
        );
        if button(ui, area(639., 0., 161., 34.), "Back to matches", None) {
            ui.close();
            return None;
        }
        if button(ui, area(535., 0., 92., 34.), "Reload", None) {
            *self = Self::new();
        }
        let library = match &mut self.library {
            Err(msg) => {
                paragraph(ui, area(0., 101., 800., 80.), msg, CORAL);
                return None;
            }
            Ok(library) if library.rows.is_empty() => {
                heading(ui, at(0., 115.), "No saved ranges on this Mac", 20., TEXT);
                paragraph(
                    ui,
                    area(0., 148., 570., 80.),
                    "Save a pair from a Review decision, or go back and enter both ranges in Add matches.",
                    MUTED,
                );
                return None;
            }
            Ok(library) => library,
        };
        self.selected = models::list(ui, p, &library.rows, self.selected, true);
        let pair = self.selected.map(|i| &library.rows[i]);
        let (name, source, oop, ip) = match pair {
            Some(row) => (row.name.as_str(), row.street, &row.oop, &row.ip),
            None => ("Current draft", street, &ranges[0], &ranges[1]),
        };
        fit(ui, area(260., 80., 540., 34.), name, 20., TEXT);
        label(
            ui,
            at(260., 144.),
            format!("{source:?} assumptions   ·   Your seat can change from hand to hand."),
            14.,
            MUTED,
        );
        models::range_text(ui, at(256., 0.), name, oop, ip);
        let info = area(260., 380., 540., 66.);
        if source != street {
            paragraph(
                ui,
                info,
                format!("Choose a {street:?} pair, or go back and switch to {source:?}."),
                GOLD,
            );
        } else if let Some(i) = self.selected {
            paragraph(
                ui,
                info,
                "Preview replaces both draft ranges and checks each hand. Only Add selected changes your queue.",
                TEXT,
            );
            if button(
                ui,
                area(612., 440., 188., 42.),
                "Preview matches",
                Some(MINT),
            ) && !repeating(ui)
            {
                if let Err(msg) = library.current() {
                    self.library = Err(msg);
                    ui.ctx().request_repaint();
                    return None;
                }
                // Retain just the file bytes for a second check when Add is confirmed.
                let mut snapshot = std::mem::take(library);
                let row = snapshot.rows.swap_remove(i);
                snapshot.rows.clear();
                return Some((row, snapshot));
            }
        } else if library.rows.iter().any(|row| row.street == street) {
            paragraph(
                ui,
                info,
                format!(
                    "Choose a saved {street:?} pair on the left, or go back to edit your draft."
                ),
                MUTED,
            );
        } else {
            paragraph(
                ui,
                info,
                format!("No saved {street:?} pairs. Go back to enter ranges or switch streets."),
                GOLD,
            );
        }
        None
    }
}
