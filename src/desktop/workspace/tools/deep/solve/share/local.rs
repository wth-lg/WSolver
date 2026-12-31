pub(crate) mod book;
pub(crate) mod edit;
use super::{Choices, Spot, amount, describe, key, name, setup};
use crate::desktop::{fields::named_input, paint::*};
use book::Book;
use eframe::egui::*;

const COUNT: usize = 6;
pub(super) struct Shelf {
    book: Result<Book, String>,
    edit: Option<edit::Editor>,
    name: String,
    page: usize,
    error: Option<String>,
    saved: bool,
    selected: Option<usize>,
}

impl Shelf {
    pub fn new() -> Self {
        Self {
            edit: None,
            book: Book::load(),
            name: String::new(),
            page: 0,
            error: None,
            saved: false,
            selected: None,
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        b: Rect,
        spot: &Spot,
        prefs: Choices,
    ) -> Option<Option<(Spot, Choices)>> {
        if let (Some(i), Ok(book)) = (self.selected, &mut self.book) {
            let entry = &book.entries[i];
            let (next, choices) = super::unpack(entry.study.clone()).expect("checked on load");
            let split = b.left() + b.width() * 0.57;
            super::super::super::felt::show(ui, b.with_max_x(split - 6.), &next, next.pos());
            let side = b.with_min_x(split + 6.);
            panel(ui, side);
            let r = side.shrink(22.);
            if let Some(editor) = &mut self.edit {
                let count = book.entries.len();
                if editor.show(ui, head, r, book, i) {
                    if book.entries.len() < count {
                        self.selected = None;
                        self.page = self.page.min(book.entries.len().saturating_sub(1) / COUNT);
                    }
                    self.edit = None;
                    self.saved = false;
                    self.error = None;
                    ui.ctx().request_discard("Updated saved decisions");
                }
                return None;
            }
            heading(ui, head.left_center(), "Review a saved decision", 20., TEXT);
            if button(
                ui,
                rect(head.right() - 316., head.top(), 143., head.height()),
                "Manage",
                None,
            ) {
                self.edit = Some(edit::Editor::new(&entry.name));
                ui.ctx().request_discard("Manage saved decision");
                return None;
            }
            if button(
                ui,
                head.with_min_x(head.right() - 164.),
                "Back to saved",
                None,
            ) || key(ui, Key::Escape)
            {
                self.selected = None;
                ui.ctx().request_discard("View saved tables");
                return None;
            }
            let at = |y| r.with_min_y(r.top() + y);
            let info = describe(&next, choices);
            let note = "Using this setup replaces the current table. You can change the options or solve again. Saved prices are not included.";
            heading(ui, r.min + vec2(0., 12.), "On this Mac", 19., TEXT);
            paragraph(ui, at(43.).with_max_y(r.top() + 140.), &entry.name, MINT);
            paragraph(ui, at(155.).with_max_y(r.top() + 277.), &info, TEXT);
            paragraph(ui, at(285.).with_max_y(r.bottom() - 59.), note, MUTED);
            readout(
                ui,
                r.with_max_y(r.bottom() - 57.),
                "review saved setup",
                || format!("{}. {info}. {note}", entry.name),
            );
            if button(ui, r.with_min_y(r.bottom() - 42.), "Use setup", Some(MINT)) {
                match book.check() {
                    Ok(()) => return Some(Some((next, choices))),
                    Err(e) => {
                        self.error = Some(e);
                        self.selected = None;
                        ui.ctx().request_discard("Reload changed setups");
                    }
                }
            }
            return None;
        }
        heading(ui, head.left_center(), "Saved preflop setups", 20., TEXT);
        if button(ui, head.with_min_x(head.right() - 152.), "Back", None) || key(ui, Key::Escape) {
            return Some(None);
        }
        if button(
            ui,
            rect(head.right() - 305., head.top(), 144., head.height()),
            "Reload",
            None,
        ) {
            self.book = Book::load();
            self.page = 0;
            self.saved = false;
            self.error = None;
        }
        let x = b.left() + b.width() * 0.435;
        let left = b.with_max_x(x - 6.);
        let right = b.with_min_x(x + 6.);
        panel(ui, left);
        panel(ui, right);
        let book = match &mut self.book {
            Ok(book) => book,
            Err(e) => {
                paragraph(ui, left.shrink(24.), e.as_str(), CORAL);
                readout(ui, left, "missing setups", || e.clone());
                return None;
            }
        };
        let r = left.shrink(20.);
        let at = |y| r.min + vec2(0., y);
        let band = |y, z| r.with_min_y(at(y).y).with_max_y(at(z).y);
        heading(ui, at(12.), "Save this decision", 19., TEXT);
        let current = describe(spot, prefs);
        paragraph(ui, band(42., 162.), &current, MINT);
        readout(ui, band(40., 162.), "save preflop table", || {
            current.clone()
        });
        let mut note = "Save the public moves and solver settings on this Mac. Reopen later and choose Solve here for fresh prices.";
        if spot.pos().actor().is_some() {
            label(ui, at(186.), "Name   ·   Up to 32 characters", 15., MUTED);
            if named_input(
                ui,
                band(208., 250.),
                "local preflop name",
                "Preflop setup name",
                &mut self.name,
                false,
            ) {
                self.error = None;
                self.saved = false;
            }
            if button(ui, band(264., 304.), "Save decision", Some(MINT)) {
                match book.save(&self.name, setup(spot, prefs)) {
                    Ok(()) => {
                        self.error = None;
                        self.name.clear();
                        self.saved = true;
                        self.page = 0;
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.saved = false;
                    }
                }
            }
            if self.saved {
                note = "Saved on this Mac. Choose the name to review the setup before using it.";
            }
        } else {
            note = "The hand is over. Go back a move to save this decision.";
        }
        let (text, color) = self.error.as_deref().map_or((note, MUTED), |e| (e, CORAL));
        let foot = r.with_min_y(r.top() + 332.);
        paragraph(ui, foot, text, color);
        readout(ui, foot, "save status", || text.to_string());
        let r = right.shrink(20.);
        let n = book.entries.len();
        let title = format!("On this Mac   ·   {n} of {}", book::MAX);
        heading(ui, r.min + vec2(0., 13.), &title, 18., TEXT);
        readout(ui, r.with_max_y(r.top() + 32.), "setup count", || {
            title.clone()
        });
        if n == 0 {
            let empty = "No saved decisions yet. Name the current spot to find it here after closing WSolver.";
            paragraph(ui, r.with_min_y(r.top() + 62.), empty, MUTED);
            readout(ui, r.with_min_y(r.top() + 62.), "empty book", || {
                empty.to_owned()
            });
            return None;
        }
        let pages = n.div_ceil(COUNT);
        let step = ((r.height() - 103.) / COUNT as f32).min(82.);
        for (j, e) in book
            .entries
            .iter()
            .enumerate()
            .skip(self.page * COUNT)
            .take(COUNT)
        {
            let tile = rect(
                r.left(),
                r.top() + 44. + step * (j % COUNT) as f32,
                r.width(),
                step - 6.,
            );
            let response = hit(ui, tile, ("local preflop setup", j));
            let s = &e.study;
            let p = s.validate().expect("validated setup");
            let pot = p
                .bets()
                .iter()
                .map(|x| u64::from(*x + s.game.ante))
                .sum::<u64>();
            let small = format!(
                "{} seats   ·   {} moves   ·   Pot {} bb   ·   {}",
                s.game.stacks.len(),
                s.line.len(),
                amount(pot),
                name(s.schedule.reply_rule)
            );
            response.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Review {}. {small}", e.name))
            });
            let hot = response.has_focus() || response.hovered();
            ui.painter()
                .rect_filled(tile, 8, if hot { rgb(34, 52, 68) } else { WELL });
            if response.has_focus() {
                outline(ui, tile, 8, MINT);
            }
            let mut job =
                text::LayoutJob::simple(e.name.clone(), bold(16.), TEXT, tile.width() - 44.);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            let line = ui.painter().layout_job(job);
            let offset = tile.left_center() + vec2(13., -10.);
            ui.painter()
                .galley(offset - vec2(0., line.size().y / 2.), line, TEXT);
            label(ui, offset + vec2(0., 21.), small, 14., MUTED);
            ui.painter().text(
                tile.right_center() - vec2(15., 0.),
                Align2::RIGHT_CENTER,
                "→",
                bold(17.),
                MINT,
            );
            if response.on_hover_text(&e.name).clicked() {
                self.selected = Some(j);
                ui.ctx().request_discard("Review this saved table");
                return None;
            }
        }
        if pages > 1 {
            let line = r.with_min_y(r.bottom() - 37.);
            if self.page > 0 && button(ui, line.with_max_x(r.left() + 118.), "Previous", None) {
                self.page -= 1;
                ui.ctx().request_discard("Previous saved setups");
            }
            if self.page + 1 < pages && button(ui, line.with_min_x(r.right() - 118.), "Next", None)
            {
                self.page += 1;
                ui.ctx().request_discard("Next saved setups");
            }
            let msg = format!("Page {} of {pages}", self.page + 1);
            ui.painter()
                .text(line.center(), Align2::CENTER_CENTER, &msg, bold(15.), TEXT);
            readout(
                ui,
                line.shrink2(vec2(121., 0.)),
                "saved setups page",
                || msg.clone(),
            );
        }
        None
    }
}
