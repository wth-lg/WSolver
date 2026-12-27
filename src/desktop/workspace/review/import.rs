use super::*;
use std::{fs::File, io::Read, path::Path};
use wsolver::MAX_INPUT_BYTES;

#[derive(Default)]
pub(super) struct Draft {
    text: String,
    error: Option<String>,
}

fn read(path: &Path) -> Result<String, String> {
    let regular = "Drop a regular UTF-8 text file.";
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(regular.into());
    }
    let file = File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err(regular.into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err("File exceeds 1 MiB.".into());
    }
    String::from_utf8(bytes).map_err(|_| regular.into())
}

impl Table {
    pub(super) fn confirm_replace(&mut self, ctx: &Context) {
        let Some((source, text)) = self.pending.take() else {
            return;
        };
        let modal = Modal::new(Id::unique("replace marked list"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(vec2(452., 152.));
                heading(
                    ui,
                    r.min + vec2(0., 14.),
                    "Replace this hand list?",
                    22.,
                    TEXT,
                );
                let n = self.filter.marks.rows.len();
                let noun = if n == 1 { "hand" } else { "hands" };
                let message = format!(
                    "This clears your working notes and tags on {n} {noun} and resets the session queue. Saved copies stay on this Mac."
                );
                paragraph(ui, r.with_min_y(r.top() + 46.), message, TEXT);
                let y = r.bottom() - 38.;
                if button(ui, rect(r.left(), y, 154., 38.), "Keep current list", None) {
                    ui.close();
                }
                button(
                    ui,
                    rect(r.right() - 146., y, 146., 38.),
                    "Replace list",
                    Some(CORAL),
                )
            });
        if modal.inner {
            self.replace(source, &text);
        } else if !modal.should_close() {
            self.pending = Some((source, text));
            return;
        }
        ctx.request_discard("Review source choice");
    }

    pub(super) fn import(&mut self, ui: &mut Ui, bar: Rect) {
        if button(
            ui,
            rect(bar.right() - 146., bar.center().y - 18., 126., 36.),
            "Import hands",
            None,
        ) {
            self.draft = Some(Draft::default());
        }
        if !self.reveal
            && self.copies.is_none()
            && self.editor.is_none()
            && self.pending.is_none()
            && (self.draft.is_some()
                || self.filter.marks.rows.is_empty()
                || ui.memory(|m| m.top_modal_layer().is_none()))
            && let Some(result) = ui.input(|i| match i.raw.dropped_files.as_slice() {
                [] => None,
                [one] => Some(read(one.path())),
                _ => Some(Err("Drop one file at a time.".into())),
            })
        {
            match result {
                Ok(text) => {
                    self.draft = None;
                    self.load(Source::Imported, &text);
                }
                Err(error) => {
                    self.draft = Some(Draft {
                        error: Some(error),
                        ..Default::default()
                    })
                }
            }
        }
        let Some(draft) = &mut self.draft else { return };
        // Take the paste directly. Neither a text layout nor an undo buffer should
        // contain the hand, especially its future board and showdown.
        ui.input_mut(|input| {
            input.events.retain(|e| {
                let (Event::Paste(s) | Event::Text(s)) = e else {
                    return true;
                };
                if s.len() > MAX_INPUT_BYTES {
                    draft.text.clear();
                    draft.error = Some("History exceeds 1 MiB. Paste fewer hands.".into());
                } else {
                    draft.text.clone_from(s);
                    draft.error = None;
                }
                false
            })
        });
        let modal = Modal::new(Id::unique("import hands"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ui.ctx(), |ui| draft.show(ui));
        if modal.inner.is_some() || modal.should_close() {
            let draft = self.draft.take().unwrap();
            if modal.inner == Some(true) {
                self.load(Source::Imported, &draft.text);
            }
        }
    }
}

impl Draft {
    fn show(&mut self, ui: &mut Ui) -> Option<bool> {
        let (_, r) = ui.allocate_space(vec2(514., 286.));
        let p = r.min;
        heading(ui, p + vec2(0., 12.), "Import hands", 22., TEXT);
        paragraph(
            ui,
            rect(p.x, p.y + 41., r.width(), 58.),
            "English USD no-limit Hold’em cash from PokerStars or PokerCraft (HD/RC). One board. All-ins need two players. Fees beyond rake block only that hand. Saving is optional.",
            MUTED,
        );
        let field = rect(p.x, p.y + 96., r.width(), 90.);
        ui.painter().rect_filled(field, 8, WELL);
        let status = if self.text.is_empty() {
            "Press Cmd+V or drop a UTF-8 text file".into()
        } else {
            format!("{} bytes ready · Results hidden", self.text.len())
        };
        heading(ui, field.left_center() + vec2(16., -11.), status, 15., TEXT);
        label(
            ui,
            field.left_center() + vec2(16., 14.),
            "1 MiB limit  ·  Replaces the current list",
            14.,
            MUTED,
        );
        if button(
            ui,
            rect(field.right() - 112., field.center().y - 18., 96., 36.),
            "Paste",
            None,
        ) {
            ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
        }
        if let Some(e) = &self.error {
            fit(ui, rect(p.x, p.y + 194., r.width(), 34.), e, 14., CORAL);
        }
        if button(
            ui,
            rect(r.right() - 244., r.bottom() - 38., 100., 38.),
            "Cancel",
            None,
        ) {
            return Some(false);
        }
        if button(
            ui,
            rect(r.right() - 132., r.bottom() - 38., 132., 38.),
            "Load hands",
            Some(MINT),
        ) {
            if self.text.trim().is_empty() {
                self.error = Some("Paste a hand first.".into());
            } else {
                return Some(true);
            }
        }
        None
    }
}
