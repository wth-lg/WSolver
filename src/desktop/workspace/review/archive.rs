//! A saved copy is independent of the open list. No file access until requested.
mod data;
mod files;
mod recovery;
mod transfer;

use super::*;
use data::{NAME_LIMIT, Snapshot};
use files::{Entry, SLOTS};

#[derive(Clone, Copy)]
enum Choice {
    Open(usize),
    Queue(usize, transfer::Offer),
    Remove(usize),
}

#[derive(Default)]
pub(super) struct Copies {
    entries: Vec<Entry>,
    name: String,
    include_queue: bool,
    from_session: bool,
    focus_name: bool,
    confirm: Option<Choice>,
    recovery: Option<Box<recovery::Recovery>>,
    message: Option<(&'static str, Color32)>,
}

impl Table {
    pub(super) fn saved_copies(&mut self, ctx: &Context) {
        let Some(mut copies) = self.copies.take() else {
            return;
        };
        let confirming = copies.confirm.is_some();
        let recovering = copies.recovery.is_some();
        let modal = Modal::new(Id::unique("review copies"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ctx, |ui| copies.draw(ui, self));
        let mut done = false;
        if modal.should_close() {
            done = !confirming;
            copies.confirm = None;
        }
        match modal.inner {
            Ok(opened) => done |= opened,
            Err(error) => {
                copies.confirm = None;
                copies.message = Some((error, CORAL));
            }
        }
        if copies.confirm.is_none() {
            copies.recovery = None;
        }
        if done || copies.confirm.is_some() != confirming || recovering != copies.recovery.is_some()
        {
            ctx.request_discard("Review copies dialog changed");
        }
        if done {
            if copies.from_session && modal.inner != Ok(true) {
                self.queue.open = true;
            }
            TextEdit::store_state(ctx, Id::unique("review copy name"), Default::default());
        } else {
            self.copies = Some(copies);
        }
    }
}

fn record_count(n: usize) -> String {
    if n == 1 {
        "1 record".into()
    } else {
        format!("{n} records")
    }
}

fn copy_name(ui: &Ui, p: Pos2, name: &str, width: f32, color: Color32) {
    let size = ui
        .painter()
        .layout_no_wrap(name.to_owned(), bold(16.), color)
        .size();
    heading(ui, p, name, 16. * (width / size.x).min(1.), color);
}

impl Copies {
    pub fn from_session(include_queue: bool) -> Self {
        Self {
            from_session: true,
            include_queue,
            ..Self::new()
        }
    }

    pub fn new() -> Self {
        match files::list() {
            Ok(entries) => Self {
                entries,
                focus_name: true,
                ..Self::default()
            },
            Err(msg) => Self {
                message: Some((msg, CORAL)),
                ..Self::default()
            },
        }
    }

    fn draw(&mut self, ui: &mut Ui, table: &mut Table) -> Result<bool, &'static str> {
        if let Some(choice) = self.confirm {
            return self.confirm_action(ui, table, choice);
        }
        let (_, r) = ui.allocate_space(vec2(624., 512.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 16.), "Saved copies", 23., TEXT);
        let (back, width) = if self.from_session {
            ("Back to session", 142.)
        } else {
            ("Close", 84.)
        };
        if button(ui, area(624. - width, 0., width, 34.), back, None) {
            ui.close();
        }
        label(ui, at(0., 56.), "Unencrypted on this Mac", 15., GOLD);
        right(
            ui,
            at(624., 56.),
            "~/Library/Application Support/WSolver/Review",
            14.,
            MUTED,
        );

        let panel = area(0., 83., 624., 152.);
        ui.painter().rect_filled(panel, 10, WELL);
        heading(
            ui,
            at(16., 106.),
            format!(
                "Save this view  ·  {} of {} shown  ·  {} marked in all",
                table.filter.hits.len(),
                table.hands.len(),
                table.filter.marks.rows.len()
            ),
            16.,
            TEXT,
        );
        label(
            ui,
            at(16., 134.),
            "Keeps filters, replay step, notes, tags and all original text, even hidden or rejected hands.",
            14.,
            TEXT,
        );
        let count = table.queue.count();
        if count > 0 && !table.queue.busy() {
            ui.put(
                area(16., 144., 370., 29.),
                Checkbox::new(
                    &mut self.include_queue,
                    RichText::new(format!(
                        "Include queue ({count}), ranges, time limit and speed"
                    ))
                    .size(14.)
                    .color(TEXT),
                ),
            );
            right(ui, at(608., 158.), "Grades are never saved", 14., MUTED);
        } else {
            self.include_queue = false;
            let message = if table.queue.busy() {
                "To include the queue, wait for grading to finish."
            } else {
                "Queues and grades stay in memory. Save a new copy to keep later edits."
            };
            label(ui, at(16., 156.), message, 14., MUTED);
        }
        let enter = self.input(ui, area(16., 179., 434., 38.));
        if button(ui, area(462., 179., 146., 38.), "Save copy", Some(MINT)) || enter {
            self.entries = files::save(Snapshot::capture(
                self.name.trim(),
                table,
                self.include_queue,
            )?)?;
            self.include_queue = false;
            self.name.clear();
            TextEdit::store_state(ui.ctx(), Id::unique("review copy name"), Default::default());
            self.message = Some((
                "Copy saved. You can reopen it here after restarting WSolver.",
                MINT,
            ));
        }
        if let Some((msg, color)) = self.message {
            label(ui, at(0., 258.), msg, 14., color);
        }
        heading(
            ui,
            at(0., 298.),
            format!("On this Mac  ·  {} of {SLOTS} slots", self.entries.len()),
            16.,
            TEXT,
        );
        if button(ui, area(528., 282., 96., 32.), "Refresh", None) {
            self.entries = files::list()?;
            self.message = None;
        }
        if self.entries.is_empty() {
            if self.message.is_none() {
                label(
                    ui,
                    at(0., 350.),
                    "No saved copies yet. Give this list a name to keep it here.",
                    15.,
                    MUTED,
                );
            }
        } else {
            let mut transfer_from = None;
            let list = area(0., 328., 624., 184.);
            let mut child = ui.new_child(UiBuilder::new().max_rect(list));
            child.shrink_clip_rect(list);
            ScrollArea::vertical().show(&mut child, |ui| {
                for (i, entry) in self.entries.iter().enumerate() {
                    let (_, row) = ui.allocate_space(vec2(610., 58.));
                    let child = ui.new_child(UiBuilder::new().id_salt(entry.slot).max_rect(row));
                    ui.painter().rect_filled(row, 8, WELL);
                    let p = row.min + vec2(14., 18.);
                    let action = |offset| rect(row.right() - offset, row.top() + 12., 92., 34.);
                    if let Some(summary) = &entry.preview {
                        let first = if summary.queued > 0 { 304. } else { 204. };
                        let width = action(first).left() - p.x - 14.;
                        copy_name(ui, p, &summary.name, width, TEXT);
                        let mut line = p + vec2(0., 23.);
                        if summary.queued > 0 {
                            label(ui, line, format!("{} queued", summary.queued), 14., MINT);
                            line.x += 85.;
                            if button(&child, action(304.), "Queue only", None) {
                                transfer_from = Some(i);
                            }
                        }
                        fit(
                            ui,
                            rect(line.x, line.y - 10., p.x + width - line.x, 20.),
                            &summary.detail,
                            14.,
                            MUTED,
                        );
                        if button(&child, action(204.), "Open", None) {
                            self.confirm = Some(Choice::Open(i));
                        }
                    } else {
                        heading(
                            ui,
                            p,
                            format!("Unreadable copy  ·  Slot {}", entry.slot),
                            15.,
                            GOLD,
                        );
                        label(
                            ui,
                            p + vec2(0., 23.),
                            "Check file format, permissions and size (4 MiB limit).",
                            14.,
                            MUTED,
                        );
                    }
                    if entry.can_remove() && button(&child, action(104.), "Remove", None) {
                        self.confirm = Some(Choice::Remove(i));
                    }
                }
            });
            if let Some(i) = transfer_from {
                let offer = transfer::Offer::prepare(&self.entries[i], table)?;
                self.confirm = Some(Choice::Queue(i, offer));
            }
        }
        Ok(false)
    }

    fn input(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let id = Id::unique("review copy name");
        if ui.memory(|m| m.has_focus(id)) {
            ui.input_mut(|input| {
                input.events.retain(|event| {
                    let (Event::Paste(text) | Event::Text(text)) = event else {
                        return true;
                    };
                    if text.len() > 4 * NAME_LIMIT
                        || text.chars().count() > NAME_LIMIT
                        || text.contains(char::is_control)
                    {
                        self.message = Some(("Enter up to 24 characters on one line.", CORAL));
                        return false;
                    }
                    true
                })
            });
        }
        ui.painter().rect_filled(r, 8, PANEL);
        let field = ui.put(
            r.shrink2(vec2(10., 6.)),
            TextEdit::singleline(&mut self.name)
                .id(id)
                .font(FontId::proportional(15.))
                .frame(Frame::NONE)
                .char_limit(NAME_LIMIT + 1)
                .desired_width(r.width() - 20.)
                .hint_text("Copy name · up to 24 characters"),
        );
        if std::mem::take(&mut self.focus_name) {
            field.request_focus();
        }
        outline(ui, r, 8, if field.has_focus() { MINT } else { LINE });
        if field.changed() {
            self.message = None;
        }
        field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !repeating(ui)
    }

    fn confirm_action(
        &mut self,
        ui: &mut Ui,
        table: &mut Table,
        choice: Choice,
    ) -> Result<bool, &'static str> {
        let receipt;
        let (i, title, detail, action, color) = match choice {
            Choice::Queue(i, offer) => {
                receipt = offer.describe(table);
                (
                    i,
                    "Use this queue with your open hands?",
                    receipt.as_str(),
                    "Use queue",
                    MINT,
                )
            }
            Choice::Open(i) => (
                i,
                "Open this copy?",
                "This replaces your list and clears unsaved notes, tags, queued decisions and grades, including any work in progress.",
                "Open copy",
                MINT,
            ),
            Choice::Remove(i) => (
                i,
                "Remove this saved copy?",
                "This permanently deletes the file from this Mac. Your open list and its notes and tags will stay in memory.",
                "Remove copy",
                CORAL,
            ),
        };
        let entry = &self.entries[i];
        if let Some(mut recovery) = self.recovery.take() {
            if recovery.show(ui) {
                // Apply the same revision check again after the player reads the notes.
                recovery.install(table, entry.open()?);
                return Ok(true);
            }
            self.recovery = Some(recovery);
            return Ok(false);
        }
        let (_, r) = ui.allocate_space(vec2(494., 195.));
        heading(ui, r.min + vec2(0., 12.), title, 22., TEXT);
        let name = entry.preview.as_ref().map_or_else(
            || format!("Unreadable copy in slot {}", entry.slot),
            |s| s.name.clone(),
        );
        copy_name(ui, r.min + vec2(0., 53.), &name, r.width() - 8., GOLD);
        let notice;
        let queued = entry.preview.as_ref().map_or(0, |s| s.queued);
        let body = if matches!(choice, Choice::Open(_)) && queued > 0 {
            let jobs = entry.preview.as_ref().map_or(1, |s| s.jobs);
            let speed = if jobs > 1 {
                format!(" Up to {jobs} at once.")
            } else {
                String::new()
            };
            notice = format!(
                "Replaces your list, notes, tags, queue and grades. Stops current work. Restores the queue ({queued}), ranges and time limit.{speed} Choose Grade session to start."
            );
            &notice
        } else {
            detail
        };
        paragraph(ui, r.with_min_y(r.top() + 82.), body, TEXT);
        readout(
            ui,
            r.with_min_y(r.top() + 82.).with_max_y(r.bottom() - 40.),
            "copy terms",
            || format!("{title} {body}"),
        );
        let y = r.bottom() - 38.;
        if button(ui, rect(r.left(), y, 102., 38.), "Cancel", None) {
            ui.close();
        }
        if button(
            ui,
            rect(r.right() - 148., y, 148., 38.),
            action,
            Some(color),
        ) {
            match choice {
                Choice::Queue(_, offer) => {
                    offer.accept(entry, table)?;
                    return Ok(true);
                }
                Choice::Open(_) => {
                    self.recovery = entry.open()?.restore(table)?;
                    return Ok(self.recovery.is_none());
                }
                Choice::Remove(_) => {
                    self.entries = entry.remove()?;
                    self.confirm = None;
                    self.message = Some(("Saved copy removed. The open list is unchanged.", MINT));
                }
            }
        }
        Ok(false)
    }
}
