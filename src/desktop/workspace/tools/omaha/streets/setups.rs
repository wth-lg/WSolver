//! Saving is explicit. Opening produces an editable draft, never a solve.
mod find;
mod manage;
mod paste;
mod preview;

use super::{
    cards,
    draft::Draft,
    library::{Book, CAPACITY, Entry, NAME, TAG},
    training::Training,
};
use crate::desktop::{fields, paint::*};
use eframe::egui::*;
use wsolver::equity::omaha::postflop::Method;

const RESOURCE_NOTICE: &str = "Ranges saved unencrypted on this Mac   ·   After saving, the library needs WSolver 0.87 or later.";
const FORECAST_NOTICE: &str = "Ranges saved unencrypted on this Mac   ·   After saving, the library needs WSolver 0.54 or later.";

#[derive(Clone, Copy, Eq, PartialEq)]
enum Page {
    List,
    Paste,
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
    copied: bool,
    import: paste::Import,
    rename: manage::Rename,
    filter: find::Filter,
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
            copied: false,
            import: paste::Import::default(),
            rename: manage::Rename::default(),
            filter: find::Filter::default(),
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
                Page::Paste => {
                    match self
                        .import
                        .show(ui, self.book.as_mut().expect("open library"))
                    {
                        paste::Outcome::Stay => {}
                        paste::Outcome::Open(draft) => return Ok(Action::Edit(draft)),
                        paste::Outcome::Added => {
                            self.message = Some((
                                "Added to My setups. Choose Open to review the game in the editor."
                                    .into(),
                                MINT,
                            ));
                            self.filter = find::Filter::default();
                            self.page = Page::List;
                        }
                    }
                    Ok(Action::Stay)
                }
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
        if before == Page::Paste && self.page != before {
            self.import = paste::Import::default();
        }
        if before != self.page || !matches!(action, Action::Stay) {
            ctx.request_discard("Change the Omaha setup dialog");
        }
        action
    }

    fn list(&mut self, ui: &mut Ui, draft: &Draft) -> Result<Action, String> {
        let (_, r) = ui.allocate_space(vec2(724., 532.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 17.), "Omaha setups", 23., TEXT);
        if button(ui, area(586., 0., 138., 34.), "Back to editor", None) {
            return Ok(Action::Close);
        }
        if self.book.is_some()
            && button(ui, area(320., 0., 134., 34.), "Paste setup", None)
            && !repeating(ui)
        {
            self.import = paste::Import::new();
            self.message = None;
            self.page = Page::Paste;
        }
        let notice = if draft.local
            || draft.work == super::spots::Work::Full
            || super::draft::large_ranges(&draft.hands)
        {
            RESOURCE_NOTICE
        } else if matches!(draft.training.method.schedule(), Method::Predictive(_)) {
            FORECAST_NOTICE
        } else {
            "Unencrypted on this Mac   ·   Includes ranges and training choices   ·   No results"
        };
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
            self.filter = find::Filter::default();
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
        if button(ui, area(470., 0., 102., 34.), "Reload", None) {
            self.reload();
        }
        let Some(book) = &self.book else {
            return Ok(Action::Stay);
        };
        let visible = self.filter.visible(ui, at(0., 218.), book.entries());
        if book.entries().is_empty() {
            heading(ui, at(0., 305.), "Keep a starting point", 19., TEXT);
            paragraph(
                ui,
                area(0., 332., 500., 84.),
                "Save this game with a name you’ll recognize. Next time, open it in the editor and change one size or a range before solving.",
                MUTED,
            );
        } else {
            for (slot, i) in visible.into_iter().enumerate() {
                let row = area(0., 288. + slot as f32 * 84., 724., 74.);
                let entry = &book.entries()[i];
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
                        self.copied = false;
                        self.page = page;
                    }
                }
            }
        }
        Ok(Action::Stay)
    }

    fn confirm(&mut self, ui: &mut Ui, i: usize) -> Result<Action, String> {
        let book = self.book.as_ref().expect("selected book");
        let entry = &book.entries()[i];
        let (_, r) = ui.allocate_space(vec2(660., 508.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 16.), "Open this setup?", 23., TEXT);
        right(ui, at(660., 16.), &entry.tag, 15., MUTED);
        preview::details(ui, at(0., 40.), entry);
        let warning = "Opening replaces unsaved edits. Check both ranges in the editor before solving. Your last result stays available until a new solve finishes.";
        let bounds = area(0., 361., 660., 48.);
        paragraph(ui, bounds, warning, GOLD);
        readout(ui, bounds, "warning", || warning.to_owned());
        let (note, color) = if self.copied {
            (
                "Copied one setup, including both ranges. Your clipboard may sync across devices.",
                MINT,
            )
        } else {
            (
                "Copy puts both ranges on your clipboard in plain text. Other apps or synced devices may see them.",
                MUTED,
            )
        };
        let bounds = area(0., 415., 660., 45.);
        paragraph(ui, bounds, note, color);
        readout(ui, bounds, "clipboard", || note.to_owned());
        if button(ui, area(0., 468., 112., 40.), "Cancel", None) {
            ui.close();
            return Ok(Action::Stay);
        }
        if button(ui, area(332., 468., 152., 40.), "Copy setup", None) && !repeating(ui) {
            ui.ctx().copy_text(book.export(i)?);
            self.copied = true;
            ui.ctx().request_repaint();
        }
        if button(ui, area(500., 468., 160., 40.), "Open setup", Some(MINT)) && !repeating(ui) {
            return book.open(i).map(Box::new).map(Action::Edit);
        }
        Ok(Action::Stay)
    }
}
