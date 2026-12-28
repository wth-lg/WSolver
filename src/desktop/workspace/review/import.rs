mod batch;
mod preview;

use super::*;
use batch::{List, Preview};
use preview::Choice;
use std::{fs::OpenOptions, io::Read, path::Path};
use wsolver::MAX_INPUT_BYTES;

const FILES: usize = 6;
pub(super) const OHH_RULES: &str = "OHH 1.4.9 · USD no-limit Hold’em cash. 2–10 seats, occupied button, full blinds, one board and pot. At larger tables, all-ins require two players with chips left and equal contributions at street start. Separate hands with a blank line.";

#[derive(Default)]
pub(super) struct Draft {
    text: String,
    ohh: bool,
    error: Option<String>,
}

fn is_ohh(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ohh"))
}

fn read(path: &Path, left: &mut usize) -> Result<String, &'static str> {
    let regular = "Use a regular UTF-8 text file, with no symbolic links.";
    let large = "Drop up to 1 MiB in total, including rejected hands.";
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(0x20000000 | 0x0004); // Darwin O_NOFOLLOW_ANY | O_NONBLOCK
    }
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(regular);
    }
    let file = options.open(path).map_err(|_| regular)?;
    let meta = file.metadata().map_err(|_| regular)?;
    if !meta.is_file() {
        return Err(regular);
    }
    if meta.len() > *left as u64 {
        return Err(large);
    }
    let mut bytes = Vec::new();
    file.take(*left as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| regular)?;
    *left = left.checked_sub(bytes.len()).ok_or(large)?;
    String::from_utf8(bytes).map_err(|_| regular)
}

pub(super) struct Pending {
    source: Source,
    list: List,
    filter: filter::Filter,
    counts: String,
    cleared: Option<String>,
    preview: Option<Preview>,
    refused_drop: bool,
}

impl Table {
    pub(super) fn load(&mut self, source: Source, mut files: Vec<String>, graded: bool) {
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

        let multiple = files.len() > 1;
        let imported = self.source.imported() && source.imported();
        let (preview, list) = if source.imported() || multiple {
            // Replaying an older prefix with new rules can move notes to another hand.
            let separate = if imported && self.source != source {
                Some("English and OHH hands need separate lists. Replace this list or keep it.")
            } else if imported && self.ohh_reader != OhhReader::V3 {
                Some(
                    "This copy uses older OHH rules. To protect your notes, keep this list or replace it with a separate list. Saved copies stay on this Mac.",
                )
            } else {
                None
            };
            let current = (imported && separate.is_none())
                .then_some((self.text.as_str(), self.hands.as_ref()));
            match Preview::prepare(source, files, current) {
                Ok((mut preview, list)) => {
                    if let Some(reason) = separate {
                        preview.add = Some(Err(reason));
                    }
                    // Keep the one-step path for existing English files. ACR users
                    // can check the incoming IDs before installing their first list.
                    let direct = !imported
                        && !multiple
                        && source == Source::Imported
                        && preview.total.new > 0
                        && preview.total.conflicts == 0
                        && preview.acr == 0;
                    ((!direct).then_some(preview), list)
                }
                Err(error) => {
                    self.draft = Some(Draft {
                        ohh: source == Source::Ohh,
                        error: Some(error.into()),
                        ..Draft::default()
                    });
                    return;
                }
            }
        } else {
            (None, List::parse(source, files.pop().unwrap()))
        };
        let filter = filter::Filter::load(&list.records);
        if preview.is_none() && cleared.is_empty() {
            self.install(source, list.text, list.records, filter);
            return;
        }
        if imported {
            cleared.insert(0, format!("Current list ({} imported)", self.hands.len()));
        }
        let rejected = list
            .records
            .iter()
            .filter(|r| r.identity().is_none())
            .count();
        let duplicates = history::duplicates(&list.records).len();
        let usable = list.records.len() - rejected - duplicates;
        let counts = if multiple {
            format!("Usable  {usable}    ·    First playable hand per incoming ID")
        } else {
            format!(
                "Usable  {usable}    ·    Duplicates  {duplicates}    ·    Rejected  {rejected}"
            )
        };
        self.pending = Some(Box::new(Pending {
            source,
            list,
            filter,
            counts,
            cleared: (usable > 0 && !cleared.is_empty()).then(|| cleared.join(" · ")),
            preview,
            refused_drop: false,
        }));
    }

    pub(super) fn confirm_replace(&mut self, ctx: &Context) -> bool {
        let Some(mut pending) = self.pending.take() else {
            return false;
        };
        let extra = ctx.input(|i| !i.raw.dropped_files.is_empty());
        pending.refused_drop |= extra;
        let modal = Modal::new(Id::unique("replace review list"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| match &pending.preview {
                Some(preview) => preview.show(ui, pending.refused_drop, pending.cleared.is_some()),
                None => pending.warning(ui),
            });
        let choice = if modal.should_close() {
            Some(Choice::Cancel)
        } else if extra || ctx.input(|i| i.key_pressed(Key::Enter)) {
            None
        } else {
            modal.inner
        };
        match choice {
            Some(Choice::Add) => {
                let Some(Ok(list)) = pending.preview.unwrap().add else {
                    unreachable!()
                };
                // Keep the original indices, including errors and duplicates. Any running
                // analysis still owns the exact same prefix through its Arc.
                let empty = self.filter.hits.is_empty();
                self.filter.reindex(&list.records);
                self.text = list.text;
                self.hands = list.records.into();
                if empty {
                    self.first();
                }
            }
            Some(Choice::Replace) if pending.preview.is_some() && pending.cleared.is_some() => {
                pending.preview = None;
                self.pending = Some(pending);
            }
            Some(Choice::Replace) => {
                self.install(
                    pending.source,
                    pending.list.text,
                    pending.list.records,
                    pending.filter,
                );
            }
            Some(Choice::Cancel) => {}
            None => {
                self.pending = Some(pending);
                return true;
            }
        }
        ctx.request_discard("Review source choice");
        true
    }

    pub(super) fn import(&mut self, ui: &mut Ui, bar: Rect) -> Option<(Source, Vec<String>)> {
        if button(ui, bar.with_min_x(bar.right() - 108.), "Import hands", None) {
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
                files if files.len() > FILES => {
                    Some(Err(format!("Drop up to {FILES} files together.")))
                }
                files => {
                    let ohh = is_ohh(files[0].path());
                    if files.iter().any(|file| is_ohh(file.path()) != ohh) {
                        return Some(Err(
                            "Drop .ohh files separately from English histories.".into()
                        ));
                    }
                    let source = if ohh { Source::Ohh } else { Source::Imported };
                    let mut left = MAX_INPUT_BYTES;
                    Some(
                        files
                            .iter()
                            .enumerate()
                            .map(|(i, file)| {
                                read(file.path(), &mut left)
                                    .map_err(|e| format!("File {}. {e}", i + 1))
                            })
                            .collect::<Result<Vec<_>, _>>()
                            .map(|files| (source, files)),
                    )
                }
            })
        {
            match result {
                Ok(batch) => {
                    self.draft = None;
                    return Some(batch);
                }
                Err(error) => {
                    self.draft = Some(Draft {
                        ohh: ui.input(|i| i.raw.dropped_files.iter().all(|f| is_ohh(f.path()))),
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
                let Event::Paste(s) = e else {
                    return !matches!(e, Event::Text(_));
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
                let source = if draft.ohh {
                    Source::Ohh
                } else {
                    Source::Imported
                };
                return Some((source, vec![draft.text]));
            }
        }
        None
    }
}

impl Pending {
    fn warning(&self, ui: &mut Ui) -> Option<Choice> {
        let (_, r) = ui.allocate_space(vec2(556., 294.));
        let usable = self.cleared.is_some();
        let title = if usable {
            "Replace this hand list?"
        } else {
            "No hands could be replayed"
        };
        heading(ui, r.min + vec2(0., 14.), title, 22., TEXT);
        let source = match self.source {
            Source::Examples => "Examples",
            Source::AllIns => "All-ins",
            Source::Imported => "Incoming hands only",
            Source::Ohh => "Incoming Open Hand History only",
        };
        label(ui, r.min + vec2(0., 55.), source, 14., MUTED);
        heading(ui, r.min + vec2(0., 79.), &self.counts, 16., MINT);
        let (what, detail) = if let Some(work) = &self.cleared {
            ("Work that will be cleared", work.as_str())
        } else {
            (
                "Your current list is unchanged",
                "Include each complete English USD cash hand with its header and summary, then try again.",
            )
        };
        label(ui, r.min + vec2(0., 117.), what, 14., MUTED);
        paragraph(ui, r.with_min_y(r.top() + 137.), detail, TEXT);
        let note = r.min + vec2(0., 221.);
        if self.refused_drop {
            label(
                ui,
                note,
                "Extra drop ignored. Finish here before importing again.",
                14.,
                GOLD,
            );
        } else if usable {
            label(ui, note, "Saved copies stay on this Mac.", 14., MUTED);
        }
        let y = r.bottom() - 38.;
        if button(ui, rect(r.left(), y, 154., 38.), "Keep current list", None) {
            return Some(Choice::Cancel);
        }
        if usable
            && button(
                ui,
                rect(r.right() - 146., y, 146., 38.),
                "Replace list",
                Some(CORAL),
            )
            && !repeating(ui)
        {
            return Some(Choice::Replace);
        }
        None
    }
}

impl Draft {
    fn show(&mut self, ui: &mut Ui) -> Option<bool> {
        let (_, r) = ui.allocate_space(vec2(514., 342.));
        let p = r.min;
        heading(ui, p + vec2(0., 12.), "Import hands", 22., TEXT);
        for (ohh, name, x, width) in [
            (false, "English text", 0., 140.),
            (true, "Open Hand History", 148., 180.),
        ] {
            if button(
                ui,
                rect(p.x + x, p.y + 40., width, 34.),
                name,
                (self.ohh == ohh).then_some(MINT),
            ) {
                self.ohh = ohh;
                self.error = None;
            }
        }
        paragraph(
            ui,
            rect(p.x, p.y + 89., r.width(), 58.),
            if self.ohh {
                OHH_RULES
            } else {
                "English USD no-limit Hold’em cash from PokerStars or PokerCraft (HD/RC). One board. All-ins need two players. Fees beyond rake block only that hand. Saving is optional."
            },
            MUTED,
        );
        let field = rect(p.x, p.y + 152., r.width(), 90.);
        ui.painter().rect_filled(field, 8, WELL);
        let status = if self.ohh && self.text.is_empty() {
            "Press Cmd+V or drop up to 6 .ohh files".into()
        } else if self.text.is_empty() {
            "Press Cmd+V or drop up to 6 files".into()
        } else {
            format!("{} bytes ready · Results hidden", self.text.len())
        };
        heading(ui, field.left_center() + vec2(16., -11.), status, 15., TEXT);
        label(
            ui,
            field.left_center() + vec2(16., 14.),
            "1 MiB total  ·  Preview before adding",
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
            paragraph(ui, rect(p.x, p.y + 252., r.width(), 45.), e, CORAL);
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
            } else if !self.ohh
                && self
                    .text
                    .trim_start_matches('\u{feff}')
                    .trim_start()
                    .starts_with('{')
            {
                self.error = Some("Choose Open Hand History for pasted OHH data.".into());
            } else {
                return Some(true);
            }
        }
        None
    }
}
