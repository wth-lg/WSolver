mod edit;
mod find;
mod open;
use super::{super::methods::name, FULL, bb};
use crate::desktop::{
    paint::*,
    store::drills::{Book, Entry},
};
use edit::Editor;
use eframe::egui::*;
use find::{Collection, Filter, Row};

pub(in super::super::super) struct Shelf {
    book: Result<Collection, String>,
    mode: Filter,
    filter: String,
    cursor: usize,
    edit: Option<Editor>,
    play: open::Panel,
}

impl Shelf {
    pub fn open() -> Self {
        Self {
            book: Collection::load(),
            mode: Filter::default(),
            filter: String::new(),
            cursor: 0,
            edit: None,
            play: open::Panel::default(),
        }
    }

    pub fn refresh(&mut self) {
        if self.edit.is_none() {
            self.book = Collection::load();
            self.mode = Filter::default();
            self.cursor = 0;
            self.filter.clear();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect) {
        let row = body.with_max_y(body.top() + 36.);
        let r = body.with_min_y(row.bottom() + 12.);
        if self.play.show(ui, row, r) {
            if self.play.closed() {
                self.refresh();
            }
            return;
        }
        let title = "Saved drills";
        heading(ui, row.left_center(), title, 21., TEXT);
        readout(
            ui,
            row.with_max_x(row.left() + 200.),
            "saved drills heading",
            || title.into(),
        );
        if self.edit.is_none() && button(ui, row.with_min_x(row.right() - 122.), "Reload", None) {
            self.refresh();
        }
        let Collection { book, rows: index } = match &mut self.book {
            Ok(book) => book,
            Err(e) => {
                panel(ui, r);
                paragraph(ui, r.shrink(26.), e.as_str(), CORAL);
                readout(ui, r, "saved drills", || e.clone());
                return;
            }
        };
        if let Some(edit) = &mut self.edit {
            if edit.show(ui, r, book) {
                self.edit = None;
                self.refresh();
                ui.ctx().request_discard("Reopen saved drills");
            }
            return;
        }
        let help = "You can also search by seat, street or board. Try BB flop or Qs 8h.";
        let tip = row
            .with_min_x(row.left() + 164.)
            .with_max_x(row.right() - 134.);
        if let Some(title) = self.play.paused(book) {
            let resume = tip.with_min_x(tip.right() - 167.);
            let note = tip.with_max_x(resume.left() - 16.);
            let name = format!("Paused   ·   {title}");
            let warning = "Opening another set or closing this window ends this attempt.";
            line(ui, note.with_max_y(note.top() + 18.), &name, 15.);
            label(ui, note.left_bottom() - vec2(0., 7.), warning, 13., MUTED);
            readout(ui, note, "paused set", || format!("{name}. {warning}"));
            if button(ui, resume, "Resume attempt", Some(BLUE)) {
                self.play.reopen();
                ui.ctx().request_discard("Return to the paused question");
                return;
            }
        } else {
            label(ui, tip.left_center(), help, 15., MUTED);
            readout(ui, tip, "search examples", || help.into());
        }
        let left = r.with_max_x(r.left() + 0.46 * r.width());
        let right = r.with_min_x(left.right() + 14.);
        panel(ui, left);
        panel(ui, right);
        let list = left.shrink(18.);
        let detail = right.shrink(24.);
        let field = list.with_max_y(list.top() + 41.);
        ui.painter().rect_filled(field, 8, WELL);
        let search = ui.put(
            field.shrink2(vec2(10., 6.)),
            TextEdit::singleline(&mut self.filter)
                .frame(Frame::NONE)
                .hint_text("Find a drill by name")
                .font(FontId::proportional(16.))
                .char_limit(48)
                .desired_width(f32::INFINITY),
        );
        search.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Find a drill by name"));
        outline(ui, field, 8, if search.has_focus() { MINT } else { LINE });
        let tabs = rect(list.left(), field.bottom() + 10., list.width(), 34.);
        if self.mode.show(ui, tabs) || search.changed() {
            self.cursor = 0;
        }
        let needle = self.filter.to_lowercase();
        let rows = book
            .entries()
            .iter()
            .zip(index.iter())
            .filter(|(_, row)| row.matches(&needle, self.mode))
            .collect::<Vec<_>>();
        if rows.is_empty() {
            let note = if book.entries().is_empty() {
                "No drills saved yet. Save a decision from practice to see it here."
            } else {
                "No matching names or spots. Try another term or clear the search and filters."
            };
            paragraph(ui, list.with_min_y(tabs.bottom() + 25.), note, MUTED);
            readout(
                ui,
                list.with_min_y(tabs.bottom()),
                "saved drills list",
                || note.into(),
            );
            if !book.entries().is_empty() {
                if button(
                    ui,
                    list.with_min_y(list.bottom() - 42.),
                    "Clear search",
                    Some(BLUE),
                ) {
                    self.filter.clear();
                    self.mode = Filter::default();
                    self.cursor = 0;
                }
                let title = "Search saved drills";
                let hint = "Combine a seat and a street like BB flop, or enter cards from the board like Qs 8h. Only the face-up cards are searchable.";
                heading(ui, detail.left_top() + vec2(0., 20.), title, 22., TEXT);
                paragraph(ui, detail.with_min_y(detail.top() + 66.), hint, MUTED);
                readout(ui, detail, "search tips", || format!("{title}. {hint}"));
                return;
            }
            let at = |x, y| detail.min + vec2(x, y);
            let example = [43, 26, 4];
            heading(ui, at(0., 15.), "Your first drill", 23., TEXT);
            for (i, c) in example.into_iter().enumerate() {
                card(
                    ui,
                    Rect::from_min_size(at(i as f32 * 64., 62.), vec2(55., 76.)),
                    c,
                );
            }
            let example_title = "The button bets 11.5 bb. Call or fold?";
            heading(ui, at(0., 181.), example_title, 17., TEXT);
            let how = "Select Call or fold? above. Choose Save drill and give it a name. Then come back here to continue your five questions or try them again.";
            paragraph(ui, detail.with_min_y(at(0., 214.).y), how, MUTED);
            readout(ui, detail, "save a decision", || {
                format!(
                    "Your first drill. {}. {example_title} {how}",
                    card_names(&example)
                )
            });
            return;
        }
        let n = rows.len();
        self.cursor = self.cursor.min(n - 1);
        let h = 60.;
        let per_page = (((list.height() - 148.) / h) as usize).clamp(1, 9);
        let bottom = list.with_min_y(list.bottom() - 36.);
        let prev = bottom.with_max_x(list.left() + 100.);
        let next = bottom.with_min_x(list.right() - 100.);
        if self.cursor >= per_page && button(ui, prev, "Previous", None) {
            self.cursor = (self.cursor / per_page - 1) * per_page;
        }
        if (self.cursor / per_page + 1) * per_page < n && button(ui, next, "Next page", None) {
            self.cursor = (self.cursor / per_page + 1) * per_page;
        }
        if !search.has_focus()
            && ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            if key(Key::ArrowUp) {
                self.cursor = self.cursor.saturating_sub(1)
            }
            if key(Key::ArrowDown) {
                self.cursor = (self.cursor + 1).min(n - 1)
            }
        }
        let start = self.cursor / per_page * per_page;
        let count = format!("{}–{} of {n}", start + 1, n.min(start + per_page));
        ui.painter().text(
            bottom.center(),
            Align2::CENTER_CENTER,
            &count,
            FontId::proportional(15.),
            MUTED,
        );
        readout(ui, bottom.shrink2(vec2(105., 0.)), "visible names", || {
            count.clone()
        });
        for (i, (e, row)) in rows.iter().enumerate().skip(start).take(per_page) {
            let slot = rect(
                list.left(),
                tabs.bottom() + 12. + (i - start) as f32 * h,
                list.width(),
                h - 6.,
            );
            let focus = i == self.cursor;
            let response = hit(ui, slot, ("saved drill", e.name.as_str()));
            let label = format!("Open drill {}", e.name);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
            ui.painter().rect_filled(
                slot,
                8,
                if focus {
                    WELL
                } else if response.hovered() {
                    LINE
                } else {
                    PANEL
                },
            );
            if focus || response.has_focus() {
                outline(ui, slot, 8, if focus { MINT } else { TEXT });
            }
            let title = slot.shrink2(vec2(13., 0.));
            line(ui, title.with_max_y(title.top() + 34.), &e.name, 17.);
            let status = format!(
                "{}   ·   {}   ·   {} of 5 answered",
                row.street, FULL[row.spot.actor], row.answered
            );
            ui.painter().text(
                title.left_bottom() - vec2(0., 16.),
                Align2::LEFT_CENTER,
                status,
                FontId::proportional(14.),
                MUTED,
            );
            if response.on_hover_text(&e.name).clicked() {
                self.cursor = i;
                ui.ctx().request_repaint();
            }
        }
        let (entry, row) = rows[self.cursor];
        preview(ui, detail, entry, row);
        let answered = row.answered;
        let label = if answered == 5 {
            "Review results".to_owned()
        } else {
            format!("Continue at hand {}", answered + 1)
        };
        let launch = rect(detail.left(), detail.bottom() - 98., detail.width(), 45.);
        let help = "Replay set starts over on the same deals. New hands keeps this spot and draws again. Save to keep changes.";
        let note = detail
            .with_min_y(detail.top() + 266.)
            .with_max_y(launch.top() - 6.);
        paragraph(ui, note, help, MUTED);
        readout(ui, note, "replay choices", || help.into());
        let w = ((launch.width() - 190.) / 2.).min(158.);
        let fresh = launch.with_min_x(launch.right() - w);
        let repeat = fresh.translate(vec2(-w - 8., 0.));
        let keep = launch.with_max_x(repeat.left() - 8.);
        let mode = button(ui, keep, &label, Some(MINT)).then_some(open::Start::Resume);
        let replay = button(ui, repeat, "Replay set", Some(BLUE));
        let draw = button(ui, fresh, "New hands", None);
        let mode = mode
            .or_else(|| replay.then_some(open::Start::Repeat))
            .or_else(|| draw.then_some(open::Start::Fresh));
        if let Some(mode) = mode {
            self.play.start(entry.clone(), mode);
            ui.ctx().request_discard("Open saved decision");
        }
        self.edit = Editor::actions(ui, detail, entry, row);
    }
}

fn line(ui: &Ui, r: Rect, s: &str, size: f32) {
    let mut job = text::LayoutJob::simple(s.to_owned(), bold(size), TEXT, r.width());
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let line = ui.painter().layout_job(job);
    ui.painter()
        .galley(r.left_center() - vec2(0., line.size().y / 2.), line, TEXT);
}

fn preview(ui: &Ui, r: Rect, e: &Entry, row: &Row) {
    let ex = &e.exercise;
    let info = row.spot;
    let at = |x, y| r.min + vec2(x, y);
    let cards = ex.bookmark.board();
    let completed = row.answered;
    let seat = format!("{}   ·   {}", FULL[info.actor], name(info.rule));
    let price = if info.cost == 0 {
        format!("Check or bet {} bb", bb(info.bet))
    } else {
        format!("Fold or call {} bb", bb(info.cost))
    };
    let money = format!("Pot {} bb   ·   {price}", bb(info.pot));
    let done = format!("{completed} of 5 answered");
    line(ui, r.with_max_y(r.top() + 40.), &e.name, 22.);
    label(ui, at(0., 62.), &seat, 16., MUTED);
    for (i, &c) in cards.iter().enumerate() {
        card(
            ui,
            Rect::from_min_size(at(i as f32 * 61., 92.), vec2(55., 76.)),
            c,
        );
    }
    heading(ui, at(0., 204.), &money, 17., TEXT);
    label(ui, at(0., 239.), &done, 16., MINT);
    readout(
        ui,
        r.with_max_y(r.top() + 261.),
        "saved drill details",
        || {
            format!(
                "{}. {seat}. {}. {money}. {done}.",
                e.name,
                card_names(cards)
            )
        },
    );
}
