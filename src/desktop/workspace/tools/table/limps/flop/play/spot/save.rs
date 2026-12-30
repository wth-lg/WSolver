use super::{FULL, bb, key, name};
use crate::desktop::{
    paint::*,
    store::drills::{Book, Entry, NAME_LIMIT},
};
use eframe::egui::*;
use wsolver::table::sampled::six::flop::Exercise;

pub(super) struct Form {
    draft: Result<Exercise, String>,
    book: Result<Book, String>,
    input: String,
    focus: bool,
    confirm: bool,
    done: bool,
    error: Option<String>,
}

impl Form {
    pub(super) fn open(draft: Result<Exercise, String>) -> Self {
        Self {
            draft,
            book: Book::load(),
            input: String::new(),
            focus: true,
            confirm: false,
            done: false,
            error: None,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        r: Rect,
        source: &mut Option<Entry>,
    ) -> bool {
        let title = if self.done {
            "Saved on this Mac"
        } else if self.confirm {
            "Update this drill?"
        } else {
            "Save this drill"
        };
        heading(ui, row.left_center(), title, 20., TEXT);
        readout(
            ui,
            row.with_max_x(row.left() + 300.),
            "save heading",
            || title.into(),
        );
        let back = if self.done {
            "Resume practice"
        } else if self.confirm {
            "Keep original"
        } else {
            "Cancel save"
        };
        if button(
            ui,
            row.with_min_x(row.right() - 178.),
            back,
            self.done.then_some(MINT),
        ) || key(ui, Key::Escape)
        {
            if self.confirm {
                self.confirm = false;
                self.focus = true;
                return false;
            }
            return true;
        }
        let r = Rect::from_center_size(r.center(), r.size().min(vec2(1112., 558.)));
        let left = r.with_max_x(r.center().x - 12.);
        let right = r.with_min_x(left.right() + 16.);
        panel(ui, left);
        panel(ui, right);
        let area = left.shrink(26.);
        let b = right.shrink(26.);
        let pt = |x, y| b.min + vec2(x, y);
        let draft = match &self.draft {
            Ok(ex) => ex,
            Err(e) => {
                paragraph(ui, area, e, CORAL);
                readout(ui, area, "cannot save", || e.clone());
                return false;
            }
        };
        summary(ui, area, draft);
        let book = match &mut self.book {
            Ok(book) => book,
            Err(e) => {
                paragraph(ui, b, e.as_str(), CORAL);
                readout(ui, b, "drill access", || e.clone());
                if button(ui, b.with_min_y(b.bottom() - 44.), "Reload", None) {
                    self.book = Book::load();
                    self.focus = true;
                }
                return false;
            }
        };
        if self.done {
            let text = "This copy includes your first answers so far. Save again after more practice to update it.";
            heading(ui, pt(0., 14.), "Ready to revisit", 23., MINT);
            let title = &source.as_ref().unwrap().name;
            paragraph(ui, b.with_min_y(pt(0., 56.).y), title, TEXT);
            paragraph(ui, b.with_min_y(pt(0., 152.).y), text, MUTED);
            readout(ui, b, "saved name", || {
                format!("Ready to revisit. {title}. {text}")
            });
            return key(ui, Key::Enter);
        }
        let active = source.as_ref().filter(|e| book.entries().contains(e));
        let mut choice = None;
        if self.confirm
            && let Some(entry) = active
        {
            heading(ui, pt(0., 16.), "Replace saved answers?", 21., TEXT);
            paragraph(ui, b.with_min_y(pt(0., 64.).y), &entry.name, MINT);
            let text = "This replaces the saved hand and previous answers with your current set. To keep both, go back and use a new name.";
            paragraph(ui, b.with_min_y(pt(0., 148.).y), text, MUTED);
            readout(
                ui,
                b.with_max_y(b.bottom() - 60.),
                "replace warning",
                || format!("Replace saved answers for {}? {text}", entry.name),
            );
            if button(
                ui,
                b.with_min_y(b.bottom() - 44.),
                "Replace saved set",
                Some(CORAL),
            ) {
                choice = Some(book.replace(entry, draft));
            }
        } else {
            self.confirm = false;
            heading(ui, pt(0., 13.), "Name your drill", 21., TEXT);
            let field = rect(b.left(), b.top() + 47., b.width(), 46.);
            ui.painter().rect_filled(field, 8, WELL);
            let edit = ui.put(
                field.shrink2(vec2(12., 7.)),
                TextEdit::singleline(&mut self.input)
                    .hint_text("e.g. Big blind vs button")
                    .char_limit(NAME_LIMIT)
                    .frame(Frame::NONE)
                    .font(FontId::proportional(17.))
                    .desired_width(f32::INFINITY),
            );
            edit.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Drill name"));
            if std::mem::take(&mut self.focus) {
                edit.request_focus()
            }
            outline(ui, field, 8, if edit.has_focus() { MINT } else { LINE });
            if edit.changed() {
                self.error = None;
            }
            let note = if source.is_some() && active.is_none() {
                "The earlier save changed. Choose a new name to keep both copies."
            } else {
                "Up to 32 characters. Your hands and first answers stay on this Mac."
            };
            paragraph(ui, b.with_min_y(pt(0., 110.).y), note, MUTED);
            readout(
                ui,
                rect(b.left(), b.top() + 108., b.width(), 65.),
                "name details",
                || note.into(),
            );
            let count = format!(
                "{} of {} drills saved",
                book.entries().len(),
                crate::desktop::store::drills::CAPACITY
            );
            label(ui, b.left_bottom() - vec2(0., 128.), &count, 14., MUTED);
            readout(
                ui,
                rect(b.left(), b.bottom() - 146., b.width(), 28.),
                "saved count",
                || count.clone(),
            );
            let save = if source.is_some() {
                "Save a copy"
            } else {
                "Save on this Mac"
            };
            if button(ui, b.with_min_y(b.bottom() - 44.), save, Some(MINT))
                || edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            {
                choice = Some(book.create(&self.input, draft));
            }
            if active.is_some()
                && button(
                    ui,
                    rect(b.left(), b.bottom() - 100., b.width(), 44.),
                    "Update saved drill",
                    None,
                )
            {
                self.confirm = true;
                self.error = None;
            }
            if let Some(msg) = &self.error {
                let h = rect(b.left(), b.top() + 185., b.width(), 78.);
                paragraph(ui, h, msg, CORAL);
                readout(ui, h, "save error", || msg.clone());
            }
        }
        match choice {
            Some(Ok(())) => {
                *source = book.entries().first().cloned();
                self.confirm = false;
                self.done = true;
                ui.ctx().request_discard("Show saved copy");
            }
            Some(Err(e)) => {
                self.error = Some(e);
                self.focus = true;
                self.confirm = false;
                self.book = Book::load();
                ui.ctx()
                    .request_discard("Retain drill and refresh saved names");
            }
            None => {}
        }
        false
    }
}

fn summary(ui: &Ui, r: Rect, draft: &Exercise) {
    let pt = |x, y| r.min + vec2(x, y);
    let Ok(info) = draft.preview() else { return };
    let cards = draft.bookmark.board();
    let count = draft
        .questions
        .iter()
        .filter(|q| q.choice.is_some())
        .count();
    let status = format!("{count} of 5 answered");
    let seat = format!("{}   ·   {}", FULL[info.actor], name(info.rule));
    heading(ui, pt(0., 14.), &seat, 21., TEXT);
    for (i, &id) in cards.iter().enumerate() {
        card(
            ui,
            Rect::from_min_size(pt(i as f32 * 62., 50.), vec2(54., 76.)),
            id,
        );
    }
    let cost = if info.cost == 0 {
        "Free to check".into()
    } else {
        format!("{} bb to call", bb(info.cost))
    };
    let pot = format!("Pot {} bb   ·   {cost}", bb(info.pot));
    heading(ui, pt(0., 166.), &pot, 18., TEXT);
    heading(ui, pt(0., 215.), &status, 17., MINT);
    let space = (r.width() - 32.) / 5.;
    for i in 0..5 {
        ui.painter().rect_filled(
            rect(
                r.left() + i as f32 * (space + 8.),
                r.top() + 242.,
                space,
                7.,
            ),
            4,
            if i < count { MINT } else { LINE },
        );
    }
    let how = "Return to this decision with the same board, earlier bets and methods. WSolver recalculates your results when you reopen it.";
    paragraph(ui, r.with_min_y(pt(0., 281.).y), how, MUTED);
    readout(ui, r, "drill preview", || {
        format!("{seat}. {}. {pot}. {status}. {how}", card_names(cards))
    });
}
