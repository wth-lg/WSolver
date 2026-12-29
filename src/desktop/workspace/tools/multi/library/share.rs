use super::*;
use wsolver::MAX_INPUT_BYTES;

#[derive(Default)]
pub(super) struct Transfer {
    text: String,
    copied: Option<(String, Color32)>,
    error: Option<String>,
    pending: Option<Job<Study>>,
}

fn export(s: &Study) -> Result<String, String> {
    let text = serde_json::to_string(s).map_err(|_| "Could not encode the current setup.")?;
    if text.len() > MAX_INPUT_BYTES {
        return Err("The setup exceeds the 1 MiB transfer limit.".into());
    }
    Ok(text)
}

impl Transfer {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
        s: &Study,
    ) -> Option<Option<Box<Study>>> {
        if let Some(done) = self.pending.as_ref().and_then(Job::poll) {
            self.pending = None;
            match done {
                Ok(study) => return Some(Some(Box::new(study))),
                Err(e) => self.error = Some(e),
            }
        }
        let left = body.with_max_x(body.left() + (body.width() * 0.37).clamp(336., 434.));
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let l = left.shrink(20.);
        let r = right.shrink(20.);
        let x = l.left();
        let y = l.top();
        heading(ui, pos2(x, y + 16.), "Copy current setup", 22., TEXT);
        let board = parse_board(&s.board).unwrap();
        for (i, &c) in board.iter().enumerate() {
            card(ui, rect(x + i as f32 * 55., y + 51., 48., 66.), c);
        }
        let note = "Copy the board, all three ranges, stacks, bets and solve settings to the clipboard. The copy leaves out saved names and results.";
        let area = rect(x, y + 147., l.width(), 111.);
        paragraph(ui, area, note, MUTED);
        readout(ui, area, "shared", || {
            format!("{}. {note}", card_names(&board))
        });
        if button(
            ui,
            rect(x, y + 264., l.width(), 41.),
            "Copy JSON",
            Some(BLUE),
        ) {
            self.copied = Some(match export(s) {
                Ok(text) => {
                    ui.ctx().copy_text(text);
                    ("Copied. Paste in another WSolver window or save as a JSON file for three-study.".into(),MINT)
                }
                Err(e) => (e, CORAL),
            });
        }
        if let Some((text, color)) = &self.copied {
            let area = rect(x, y + 324., l.width(), 100.);
            paragraph(ui, area, text, *color);
            readout(ui, area, "copied", || text.clone());
        }
        if button(
            ui,
            rect(x, l.bottom() - 39., 145., 39.),
            "Back to list",
            None,
        ) {
            return Some(None);
        }
        self.paste(ui, r);
        None
    }

    fn paste(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 16.), "Paste a setup", 22., TEXT);
        let note = "Paste one three-study JSON setup up to 1 MiB. Review opens the editor so you can check the settings before you use them.";
        let info = rect(x, y + 48., r.width(), 63.);
        paragraph(ui, info, note, MUTED);
        readout(ui, info, "paste help", || note.into());
        let area = r.with_min_y(y + 117.).with_max_y(r.bottom() - 146.);
        if fields::document(ui, area, "Three-way JSON", &mut self.text) {
            self.pending = None;
            self.error = None;
            if self.text.len() > MAX_INPUT_BYTES {
                self.text = String::new();
                self.error = Some("This paste exceeds 1 MiB. Paste a smaller setup.".into());
            }
        }
        let message = rect(x, r.bottom() - 130., r.width(), 72.);
        if let Some(e) = &self.error {
            let brief = if e.starts_with("unknown field ") {
                let field = e.split_once(", expected").map_or(e.as_str(), |pair| pair.0);
                format!("Remove the {field} and review again.")
            } else {
                e.to_owned()
            };
            let mut brief = brief.replace(char::is_control, " ");
            if let Some((byte, _)) = brief.char_indices().nth(140) {
                brief.truncate(byte);
                brief.push('…');
            }
            paragraph(ui, message, &brief, CORAL);
            readout(ui, message, "paste error", || brief.clone());
        }
        let at = rect(r.right() - 168., r.bottom() - 40., 168., 40.);
        if let Some(job) = &self.pending {
            if button(ui, at, "Stop checking", None) {
                job.stop();
            }
        } else if !self.text.trim().is_empty() && button(ui, at, "Review paste", Some(MINT)) {
            self.error = None;
            let raw = self.text.clone();
            match Job::start(ui.ctx().clone(), move |cancel, _| {
                let study: Study = from_json(raw.as_bytes())?;
                study.prepare_auto(cancel)?;
                Ok(study)
            }) {
                Ok(job) => self.pending = Some(job),
                Err(e) => self.error = Some(e),
            }
        }
    }
}
