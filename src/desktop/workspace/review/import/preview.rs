use super::*;

pub(super) enum Choice {
    Add,
    Replace,
    Cancel,
}

impl Preview {
    pub(super) fn show(&self, ui: &mut Ui, refused: bool, protect: bool) -> Option<Choice> {
        let files = if self.files.len() == 1 {
            &[][..]
        } else {
            &self.files[..]
        };
        let w = 592.;
        let extra = if self.source == Source::Ohh { 24. } else { 0. };
        let (_, r) = ui.allocate_space(vec2(w, 296. + extra + 30. * files.len() as f32));
        let p = r.min;
        heading(ui, p + vec2(0., 14.), "Preview hands", 23., TEXT);
        let caption = if self.source == Source::Ohh {
            "OHH 1.4.9  ·  USD no-limit Hold’em cash  ·  On this Mac".to_owned()
        } else if self.acr > 0 {
            format!("ACR IDs  {}    ·    On this Mac only", self.acr)
        } else {
            "On this Mac only".to_owned()
        };
        right(ui, r.right_top() + vec2(0., 14.), &caption, 14., MUTED);
        readout(ui, r.with_max_y(p.y + 32.), "preview title", || {
            format!("Preview hands. {caption}")
        });
        let columns = [222., 334., 456., w - 12.];
        label(ui, p + vec2(12., 60.), "Source", 14., MUTED);
        for (x, name) in columns
            .into_iter()
            .zip(["New", "Repeats", "Conflicts", "Rejected"])
        {
            right(ui, p + vec2(x, 60.), name, 14., MUTED);
        }
        for (i, c) in files.iter().chain([&self.total]).enumerate() {
            let total = i == files.len();
            let y = 91. + 30. * i as f32;
            let name = if total {
                ui.painter()
                    .rect_filled(rect(p.x, p.y + y - 15., w, 30.), 6, WELL);
                if files.is_empty() {
                    "Incoming".to_owned()
                } else {
                    "Total".to_owned()
                }
            } else {
                format!("File {}", i + 1)
            };
            readout(ui, rect(p.x, p.y + y - 15., w, 30.), ("preview", i), || {
                format!(
                    "{name}. New {}. Repeats {}. Conflicts {}. Rejected {}.",
                    c.new, c.repeats, c.conflicts, c.rejected
                )
            });
            heading(
                ui,
                p + vec2(12., y),
                name,
                15.,
                if total { TEXT } else { MUTED },
            );
            for (x, value) in columns
                .into_iter()
                .zip([c.new, c.repeats, c.conflicts, c.rejected])
            {
                right(
                    ui,
                    p + vec2(x, y),
                    value,
                    15.,
                    if value == 0 {
                        MUTED
                    } else if x == columns[0] {
                        MINT
                    } else {
                        TEXT
                    },
                );
            }
        }
        let note = r.bottom() - 170. - extra;
        let explanation = if let Some(rejection) = &self.rejection {
            rejection.as_str()
        } else if self.source == Source::Ohh {
            "2–10 seats, occupied button, full blinds, one board and pot. At larger tables, all-ins need two players with chips left and equal contributions at street start.\nRepeats match the first valid hand per network, site and game ID. Conflicts differ."
        } else if matches!(self.add, Some(Ok(_))) {
            "Add keeps the first playable hand per ID, starting with your list. Repeats match its text. Conflicts have the same ID but different text."
        } else {
            "Keep the first playable hand per ID in file order. Repeats match its text. Conflicts have the same ID but different text."
        };
        paragraph(ui, r.with_min_y(note), explanation, TEXT);
        let (message, color) = match &self.add {
            _ if self.rejection.is_some() && self.source == Source::Ohh => (OHH_RULES, GOLD),
            _ if self.rejection.is_some() => (
                "No playable hands. Include each complete USD cash hand from the header through the summary. Your list is unchanged.",
                GOLD,
            ),
            Some(Err(error)) => (*error, GOLD),
            Some(Ok(_)) => (
                "New hands go at the end. Your notes, grades and queue stay in place.",
                MINT,
            ),
            None if self.total.new == 0 => (
                "No playable hands. Include complete histories with headers and summaries.",
                GOLD,
            ),
            None if self.source == Source::Ohh && self.files.len() == 1 => (
                "Enter both ranges to grade a heads-up postflop decision without rake. All-in grades require two dealt seats.",
                MINT,
            ),
            None if self.files.len() == 1 => (
                "Open keeps every row. Results count only the first playable hand per ID.",
                MINT,
            ),
            None => ("Only new hands will open. Examples stay separate.", MINT),
        };
        paragraph(ui, r.with_min_y(note + 47. + extra), message, color);
        readout(
            ui,
            r.with_min_y(note).with_max_y(note + 99. + extra),
            "preview guidance",
            || format!("{explanation} {message}"),
        );
        if refused {
            label(
                ui,
                pos2(p.x, note + 102. + extra),
                "Extra drop ignored. Finish here before importing again.",
                14.,
                GOLD,
            );
        }
        let y = r.bottom() - 38.;
        if button(ui, rect(p.x, y, 144., 38.), "Keep current list", None) {
            return Some(Choice::Cancel);
        }
        if self.add.is_some() && (self.total.new > 0 || self.total.conflicts > 0) {
            if button(ui, rect(r.right() - 310., y, 132., 38.), "Replace…", None) && !repeating(ui)
            {
                return Some(Choice::Replace);
            }
        } else if self.add.is_none()
            && self.total.new > 0
            && button(
                ui,
                rect(r.right() - 162., y, 162., 38.),
                if protect { "Replace…" } else { "Open hands" },
                Some(MINT),
            )
            && !repeating(ui)
        {
            return Some(Choice::Replace);
        }
        if matches!(self.add, Some(Ok(_)))
            && button(
                ui,
                rect(r.right() - 162., y, 162., 38.),
                "Add new hands",
                Some(MINT),
            )
            && !repeating(ui)
        {
            return Some(Choice::Add);
        }
        None
    }
}
