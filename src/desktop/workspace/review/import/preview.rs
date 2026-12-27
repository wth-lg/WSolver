use super::*;

pub(super) enum Choice {
    Add,
    Replace,
    Cancel,
}

impl Preview {
    pub(super) fn show(&self, ui: &mut Ui, refused: bool, protect: bool) -> Option<Choice> {
        let w = 592.;
        let (_, r) = ui.allocate_space(vec2(w, 296. + 30. * self.files.len() as f32));
        let p = r.min;
        heading(ui, p + vec2(0., 14.), "Preview hands", 23., TEXT);
        right(
            ui,
            r.right_top() + vec2(0., 14.),
            "On this Mac only",
            14.,
            MUTED,
        );
        let columns = [222., 334., 456., w - 12.];
        label(ui, p + vec2(12., 60.), "Source", 14., MUTED);
        for (x, name) in columns
            .into_iter()
            .zip(["New", "Repeats", "Conflicts", "Rejected"])
        {
            right(ui, p + vec2(x, 60.), name, 14., MUTED);
        }
        for (i, c) in self.files.iter().chain([&self.total]).enumerate() {
            let total = i == self.files.len();
            let y = 91. + 30. * i as f32;
            let name = if total {
                ui.painter()
                    .rect_filled(rect(p.x, p.y + y - 15., w, 30.), 6, WELL);
                "Total".to_owned()
            } else if self.files.len() == 1 {
                "Incoming".into()
            } else {
                format!("File {}", i + 1)
            };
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
        let note = r.bottom() - 170.;
        paragraph(
            ui,
            r.with_min_y(note),
            if self.add.is_some() {
                "Your list wins matching IDs, then the first playable hand in file order. Repeats match the same text. Conflicts have different text for that ID."
            } else {
                "The first playable hand for each ID wins in file order. Repeats match the same text. Conflicts have different text for that ID."
            },
            TEXT,
        );
        let (message, color) = match &self.add {
            Some(Err(error)) => (*error, GOLD),
            Some(Ok(_)) => (
                "Add keeps your current hands, notes, grades and queue. Only new playable hands go at the end.",
                MINT,
            ),
            None if self.total.new == 0 => (
                "No playable hands. Include complete histories with headers and summaries.",
                GOLD,
            ),
            None => ("Open only the new hands. Examples stay separate.", MINT),
        };
        paragraph(ui, r.with_min_y(note + 47.), message, color);
        if refused {
            label(
                ui,
                pos2(p.x, note + 102.),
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
