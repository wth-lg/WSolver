//! Saving is explicit. Opening produces an editable draft, never a solve.
mod manage;

use super::{
    cards,
    draft::Draft,
    library::{Book, CAPACITY, Entry, NAME, TAG},
    training::Training,
};
use crate::desktop::{fields, paint::*};
use eframe::egui::*;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Page {
    List,
    Open(usize),
    Manage(usize),
    Remove(usize),
}

pub(super) struct Browser {
    book: Option<Book>,
    name: String,
    tag: String,
    focus: bool,
    message: Option<(String, Color32)>,
    page: Page,
    rename: manage::Rename,
}

pub(super) enum Action {
    Stay,
    Close,
    Edit(Box<Draft>),
}

fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    repeat: true,
                    pressed: true,
                    key: Key::Enter | Key::Space,
                    ..
                }
            )
        })
    })
}

fn text(ui: &mut Ui, r: Rect, s: &str, size: f32, color: Color32) {
    let mut item = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::left_to_right(Align::Center)),
    );
    item.add(
        Label::new(RichText::new(s).size(size).color(color))
            .truncate()
            .selectable(false),
    );
}

fn board(ui: &Ui, at: Pos2, entry: &Entry, w: f32) {
    if let Ok(b) = chop_solver::cards::parse_board(&entry.recipe.board) {
        cards(ui, at, w, &b, &[]);
        readout(
            ui,
            Rect::from_min_size(at, vec2(5. * (w + 7.), w * 1.36)),
            "board",
            || format!("Board, {}", card_names(&b)),
        );
    }
}

impl Browser {
    pub fn new() -> Self {
        let mut browser = Self {
            book: None,
            name: String::new(),
            tag: String::new(),
            focus: true,
            message: None,
            page: Page::List,
            rename: manage::Rename::default(),
        };
        browser.reload();
        browser
    }

    fn reload(&mut self) {
        self.message = None;
        self.book = Book::load()
            .map_err(|e| self.message = Some((e, CORAL)))
            .ok();
    }

    pub fn show(&mut self, ctx: &Context, draft: &Draft) -> Action {
        let before = self.page;
        let modal = Modal::new(Id::unique("Omaha setup library"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ctx, |ui| match before {
                Page::Open(i) => self.confirm(ui, i),
                Page::Manage(i) | Page::Remove(i) => self.manage(ui, i),
                Page::List => self.list(ui, draft),
            });
        let action = if modal.should_close() && self.page == before {
            self.page = match before {
                Page::Remove(i) => Page::Manage(i),
                Page::List => return Action::Close,
                _ => Page::List,
            };
            Action::Stay
        } else {
            modal.inner.unwrap_or_else(|err| {
                self.page = Page::List;
                self.message = Some((err, CORAL));
                Action::Stay
            })
        };
        if before != self.page || !matches!(action, Action::Stay) {
            ctx.request_discard("Change the Omaha setup dialog");
        }
        action
    }

    fn list(&mut self, ui: &mut Ui, draft: &Draft) -> Result<Action, String> {
        let (_, r) = ui.allocate_space(vec2(724., 516.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 17.), "Omaha setups", 23., TEXT);
        if button(ui, area(586., 0., 138., 34.), "Back to editor", None) {
            return Ok(Action::Close);
        }
        let notice =
            "Unencrypted on this Mac   ·   Includes ranges and training choices   ·   No results";
        label(ui, at(0., 52.), notice, 14., GOLD);
        readout(ui, area(0., 40., 724., 24.), "storage", || {
            notice.to_owned()
        });

        ui.painter().rect_filled(area(0., 74., 724., 98.), 12, WELL);
        label(
            ui,
            at(16., 98.),
            format!("Setup name  ·  up to {NAME} characters"),
            14.,
            TEXT,
        );
        label(
            ui,
            at(356., 98.),
            format!("Tag  ·  optional, up to {TAG}"),
            14.,
            TEXT,
        );
        let name = ui.make_persistent_id("Setup name");
        let tag = ui.make_persistent_id("Setup tag");
        let entering = ui.memory(|m| m.has_focus(name) || m.has_focus(tag));
        let typed = fields::input(
            ui,
            area(16., 116., 324., 38.),
            "Setup name",
            &mut self.name,
            false,
        ) | fields::input(
            ui,
            area(356., 116., 188., 38.),
            "Setup tag",
            &mut self.tag,
            false,
        );
        for (id, field) in [(name, "Setup name"), (tag, "Setup tag")] {
            ui.ctx()
                .accesskit_node_builder(id, |node| node.set_label(field));
        }
        if std::mem::take(&mut self.focus) {
            ui.memory_mut(|m| m.request_focus(name));
        }
        if typed && self.book.is_some() {
            self.message = None;
        }
        if let Some(book) = self.book.as_mut()
            && (button(ui, area(560., 116., 148., 38.), "Save setup", Some(MINT))
                || entering && ui.input(|i| i.key_pressed(Key::Enter)))
            && !repeating(ui)
        {
            book.save(self.name.trim(), self.tag.trim(), draft)?;
            self.name.clear();
            self.tag.clear();
            self.message = Some((
                "Setup saved. You can reopen it here after restarting WSolver.".into(),
                MINT,
            ));
        }
        if let Some((message, color)) = &self.message {
            let status = area(0., 182., 724., 38.);
            paragraph(ui, status, message, *color);
            readout(ui, status, "feedback", || message.clone());
        }
        if button(ui, area(622., 220., 102., 32.), "Reload", None) {
            self.reload();
        }
        let Some(book) = &self.book else {
            return Ok(Action::Stay);
        };
        heading(
            ui,
            at(0., 236.),
            format!(
                "Saved on this Mac   ·   {} of {CAPACITY}",
                book.entries().len()
            ),
            17.,
            TEXT,
        );
        if book.entries().is_empty() {
            heading(ui, at(0., 305.), "Keep a starting point", 19., TEXT);
            paragraph(
                ui,
                area(0., 332., 500., 84.),
                "Save this game with a name you’ll recognize. Next time, open it in the editor and change one size or a range before solving.",
                MUTED,
            );
        } else {
            let list = area(0., 267., 724., 249.);
            let mut child = ui.new_child(UiBuilder::new().max_rect(list));
            child.shrink_clip_rect(list);
            ScrollArea::vertical().show(&mut child, |ui| {
                for (i, entry) in book.entries().iter().enumerate() {
                    let (_, row) = ui.allocate_space(vec2(708., 74.));
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    let mut item = ui.new_child(UiBuilder::new().id_salt(i).max_rect(row));
                    ui.painter().rect_filled(row, 10, WELL);
                    let p = row.min;
                    board(&item, p + vec2(13., 18.), entry, 27.);
                    text(
                        &mut item,
                        rect(p.x + 193., p.y + 8., 313., 27.),
                        &entry.name,
                        17.,
                        TEXT,
                    );
                    let game = &entry.recipe;
                    let detail = format!(
                        "Pot {}   ·   Stacks {} / {}   ·   {}",
                        game.pot, game.stacks[0], game.stacks[1], entry.tag
                    );
                    text(
                        &mut item,
                        rect(p.x + 193., p.y + 37., 313., 26.),
                        detail.trim_end_matches([' ', '·']),
                        14.,
                        MUTED,
                    );
                    for (action, page, offset) in [
                        ("Manage", Page::Manage(i), 187.),
                        ("Open", Page::Open(i), 96.),
                    ] {
                        let region = rect(row.right() - offset, p.y + 19., 83., 36.);
                        let clicked = button(&item, region, action, None);
                        item.ctx()
                            .accesskit_node_builder(item.make_persistent_id(action), |node| {
                                node.set_description(entry.name.clone())
                            });
                        if clicked && !repeating(&item) {
                            self.message = None;
                            if let Page::Manage(_) = page {
                                self.rename = manage::Rename::from(entry);
                            }
                            self.page = page;
                        }
                    }
                }
            });
        }
        Ok(Action::Stay)
    }

    fn confirm(&self, ui: &mut Ui, i: usize) -> Result<Action, String> {
        let book = self.book.as_ref().expect("selected book");
        let entry = &book.entries()[i];
        let g = &entry.recipe;
        let (_, r) = ui.allocate_space(vec2(546., 330.));
        let at = |x, y| r.min + vec2(x, y);
        heading(ui, at(0., 16.), "Open this setup?", 23., TEXT);
        text(
            ui,
            rect(r.left(), r.top() + 39., r.width(), 28.),
            &entry.name,
            18.,
            MINT,
        );
        board(ui, at(0., 85.), entry, 38.);
        let [a, b] = g.hands.each_ref().map(|s| s.split(',').count());
        heading(
            ui,
            at(248., 98.),
            format!(
                "Pot {}    ·    Stacks {} / {}",
                g.pot, g.stacks[0], g.stacks[1]
            ),
            16.,
            TEXT,
        );
        label(
            ui,
            at(248., 126.),
            format!("Hands    {a} first to act   ·   {b} in position"),
            14.,
            MUTED,
        );
        let training = Training {
            schedule: g.schedule,
            order: g.order,
        }
        .summary();
        label(
            ui,
            at(0., 174.),
            format!(
                "{training}   ·   {} rounds   ·   Goal {}%",
                g.rounds, g.target
            ),
            15.,
            TEXT,
        );
        let warning = "Replaces your unsaved edits. Check the sizes and ranges before choosing Solve game. Your last result stays available until a new solve finishes.";
        let area = rect(r.left(), r.top() + 212., r.width(), 62.);
        paragraph(ui, area, warning, GOLD);
        readout(ui, area, "warning", || warning.to_owned());
        readout(
            ui,
            rect(r.left(), r.top() + 85., r.width(), 105.),
            "settings",
            || {
                format!(
                    "Pot {} chips. First to act, {} chips, {a} hands. In position, {} chips, {b} hands. {training}. {} rounds. Gap goal {} percent.",
                    g.pot, g.stacks[0], g.stacks[1], g.rounds, g.target
                )
            },
        );
        if button(
            ui,
            rect(r.left(), r.bottom() - 38., 116., 38.),
            "Cancel",
            None,
        ) {
            ui.close();
        }
        if button(
            ui,
            rect(r.right() - 156., r.bottom() - 38., 156., 38.),
            "Open setup",
            Some(MINT),
        ) && !repeating(ui)
        {
            return book.open(i).map(Box::new).map(Action::Edit);
        }
        Ok(Action::Stay)
    }
}
