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

pub(super) struct Pending {
    source: Source,
    text: String,
    records: Vec<Record>,
    filter: filter::Filter,
    counts: String,
    cleared: Option<String>,
    refused_drop: bool,
}

impl Table {
    pub(super) fn load(&mut self, source: Source, text: String, graded: bool) {
        let records = history::replay(&text);
        let filter = filter::Filter::load(&records);
        let mut cleared = Vec::new();
        let marked = self.filter.marks.rows.len();
        if marked > 0 {
            cleared.push(format!("Notes and tags ({marked} marked)"));
        }
        if let Some(session) = self.queue.replacement_summary() {
            cleared.push(session);
        }
        if graded {
            cleared.push("Decision grade".into());
        } else if self.grade.busy() {
            cleared.push("Pending decision analysis".into());
        }

        // A fresh import can show the parser's rejected rows. Never displace
        // an imported list or working session with only errors.
        let rejected = records.iter().filter(|r| r.review.is_none()).count();
        let replayed = records.len() - rejected;
        if cleared.is_empty() && (replayed > 0 || self.source != Source::Imported) {
            self.install(source, text, records, filter);
            return;
        }
        let duplicates = (0..records.len()).filter(|&i| filter.repeated(i)).count();
        let usable = replayed - duplicates;
        let counts = format!(
            "Usable  {usable}    ·    Duplicates  {duplicates}    ·    Rejected  {rejected}"
        );
        self.pending = Some(Box::new(Pending {
            source,
            text,
            records,
            filter,
            counts,
            cleared: (usable > 0).then(|| cleared.join(" · ")),
            refused_drop: false,
        }));
    }

    pub(super) fn confirm_replace(&mut self, ctx: &Context) -> bool {
        let Some(mut pending) = self.pending.take() else {
            return false;
        };
        pending.refused_drop |= ctx.input(|i| !i.raw.dropped_files.is_empty());
        let modal = Modal::new(Id::unique("replace review list"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(vec2(482., 258.));
                let title = if pending.cleared.is_some() {
                    "Replace this hand list?"
                } else {
                    "No hands could be replayed"
                };
                heading(ui, r.min + vec2(0., 14.), title, 22., TEXT);
                let source = match pending.source {
                    Source::Examples => "Examples",
                    Source::AllIns => "All-ins",
                    Source::Imported => "Incoming hands",
                };
                label(ui, r.min + vec2(0., 55.), source, 14., MUTED);
                heading(ui, r.min + vec2(0., 79.), &pending.counts, 16., MINT);
                let (what, detail) = match &pending.cleared {
                    Some(work) => ("Work that will be cleared", work.as_str()),
                    None => ("Your current list is unchanged", "Include each complete English USD cash hand with its header and summary, then try again."),
                };
                label(ui, r.min + vec2(0., 117.), what, 14., MUTED);
                paragraph(ui, r.with_min_y(r.top() + 133.), detail, TEXT);
                let note = r.min + vec2(0., 190.);
                if pending.refused_drop {
                    label(ui, note, "Extra drop ignored. Finish here before dropping another file.", 14., GOLD);
                } else if pending.cleared.is_some() {
                    label(ui, note, "Saved copies stay on this Mac.", 14., MUTED);
                }
                let y = r.bottom() - 38.;
                if button(ui, rect(r.left(), y, 154., 38.), "Keep current list", None) {
                    ui.close();
                }
                pending.cleared.is_some() && button(
                    ui, rect(r.right() - 146., y, 146., 38.), "Replace list", Some(CORAL),
                )
            });
        if modal.inner {
            self.install(
                pending.source,
                pending.text,
                pending.records,
                pending.filter,
            );
        } else if !modal.should_close() {
            self.pending = Some(pending);
            return true;
        }
        ctx.request_discard("Review source choice");
        true
    }

    pub(super) fn import(&mut self, ui: &mut Ui, bar: Rect) -> Option<String> {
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
            && self.results.is_none()
            && (self.draft.is_some()
                || self.queue.accepts_drop()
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
                    return Some(text);
                }
                Err(error) => {
                    self.draft = Some(Draft {
                        error: Some(error),
                        ..Default::default()
                    })
                }
            }
        }
        let draft = self.draft.as_mut()?;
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
                return Some(draft.text);
            }
        }
        None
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
