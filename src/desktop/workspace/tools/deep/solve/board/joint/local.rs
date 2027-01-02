use super::super::super::share::local::book::{Book, Item, MAX};
use super::super::super::share::local::edit::Editor as Manage;
use super::*;
use crate::desktop::store::private::ArchiveFile;
use reopen::Setup;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Record {
    text: String,
    setup: Setup,
}
impl TryFrom<String> for Record {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Ok(Self {
            setup: Setup::check(&text)?,
            text,
        })
    }
}
impl From<Record> for String {
    fn from(r: Record) -> Self {
        r.text
    }
}
impl PartialEq for Record {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}
impl Item for Record {
    const FILE: ArchiveFile = ArchiveFile {
        folder: "Turn setups",
        name: "turns.json",
        limit: 2 * 1024 * 1024,
        changed: "Saved turns changed in another window. Reload to see them.",
    };
    fn check_setup(&self) -> Result<(), String> {
        // Every record comes from the same public checks as a pasted turn.
        Ok(())
    }
}

pub(super) struct Save {
    name: String,
    item: Result<Record, String>,
    status: Option<Result<(), String>>,
}
impl Save {
    pub(super) fn new(input: Result<String, String>) -> Self {
        Self {
            name: String::new(),
            item: input.and_then(Record::try_from),
            status: None,
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, head: Rect, area: Rect) -> bool {
        heading(ui, head.left_center(), "Save turn setup", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 159.),
            "Back to turn",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let (a, b) = panels(ui, area);
        let item = match &self.item {
            Ok(r) => r,
            Err(e) => {
                paragraph(ui, a, e, CORAL);
                readout(ui, a, "turn save error", || e.clone());
                return false;
            }
        };
        item.setup.preview(ui, a);
        let at = |y| b.min + vec2(0., y);
        let band = |y, h| rect(b.left(), at(y).y, b.width(), h);
        heading(ui, at(10.), "Keep this turn", 20., TEXT);
        let note = "Save the cards, earlier bets and solver settings on this Mac. Find them in Turn lab under Saved turns.";
        paragraph(ui, band(49., 95.), note, TEXT);
        label(ui, at(165.), "Name    ·    Up to 32 characters", 15., MUTED);
        if crate::desktop::fields::named_input(
            ui,
            band(188., 43.),
            "local turn name",
            "Turn setup name",
            &mut self.name,
            false,
        ) {
            self.status = None;
        }
        if button(ui, band(248., 44.), "Save on this Mac", Some(MINT)) {
            self.status =
                Some(Book::load().and_then(|mut book| book.save(&self.name, item.clone())));
            ui.ctx().request_repaint();
        }
        let (msg, ink) = match &self.status {
            None => (
                "Opening this setup builds fresh strategies. Your current solve settings stay in place.",
                MUTED,
            ),
            Some(Ok(())) => (
                "Saved on this Mac. Reopen from Turn lab, then Saved turns.",
                MINT,
            ),
            Some(Err(e)) => (e.as_str(), CORAL),
        };
        paragraph(ui, b.with_min_y(at(323.).y), msg, ink);
        readout(ui, b, "save turn", || format!("{note} {msg}"));
        false
    }
}

fn panels(ui: &Ui, area: Rect) -> (Rect, Rect) {
    let left = area.with_max_x(area.center().x - 7.);
    let right = area.with_min_x(area.center().x + 7.);
    panel(ui, left);
    panel(ui, right);
    (left.shrink(24.), right.shrink(24.))
}

const PER_PAGE: usize = 6;
pub(super) struct Shelf {
    book: Result<Book<Record>, String>,
    page: usize,
    selected: Option<usize>,
    warning: Option<String>,
    manage: Option<Manage>,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            book: Book::load(),
            page: 0,
            selected: None,
            warning: None,
            manage: None,
        }
    }
}

impl Shelf {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
        session: &mut Option<Session>,
    ) -> bool {
        if let Some(edit) = &mut self.manage
            && let Some(index) = self.selected
            && let Ok(book) = &mut self.book
        {
            let (a, b) = panels(ui, area);
            let n = book.entries.len();
            book.entries[index].study.setup.preview(ui, a);
            if edit.show(ui, head, b, book, index) {
                self.manage = None;
                if n != book.entries.len() {
                    self.selected = None;
                    self.page = self
                        .page
                        .min(book.entries.len().saturating_sub(1) / PER_PAGE);
                }
                ui.ctx().request_discard("Review saved turns");
            }
            return false;
        }
        heading(ui, head.left_center(), "Saved turns", 20., TEXT);
        if button(ui, head.with_min_x(head.right() - 150.), "Examples", None)
            || key(ui, Key::Escape)
        {
            return true;
        }
        if button(
            ui,
            rect(head.right() - 284., head.top(), 123., head.height()),
            "Reload",
            None,
        ) {
            *self = Self::default();
            ui.ctx().request_discard("Reload saved turns");
            return false;
        }
        let (a, b) = panels(ui, area);
        let book = match &self.book {
            Ok(book) => book,
            Err(e) => {
                paragraph(ui, a, e, CORAL);
                readout(ui, a, "read saved turns", || e.clone());
                return false;
            }
        };
        let n = book.entries.len();
        let label = format!("On this Mac    ·    {n} of {MAX}");
        heading(ui, a.min + vec2(0., 9.), &label, 18., TEXT);
        readout(ui, a.with_max_y(a.top() + 28.), "turn count", || {
            label.clone()
        });
        let height = ((a.height() - 87.) / PER_PAGE as f32).min(78.);
        for (i, e) in book
            .entries
            .iter()
            .enumerate()
            .skip(self.page * PER_PAGE)
            .take(PER_PAGE)
        {
            let t = rect(
                a.left(),
                a.top() + 39. + (i % PER_PAGE) as f32 * height,
                a.width(),
                height - 6.,
            );
            let response = hit(ui, t, ("local turn", i));
            let name = &e.name;
            let cards = &e.study.setup.data.source.board;
            response.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("Review {name}. {}", card_names(cards)),
                )
            });
            let chosen = Some(i) == self.selected;
            let hot = response.hovered() || response.has_focus();
            ui.painter().rect_filled(
                t,
                9,
                if chosen {
                    rgb(16, 65, 60)
                } else if hot {
                    rgb(34, 52, 68)
                } else {
                    WELL
                },
            );
            if response.has_focus() {
                outline(ui, t, 9, MINT);
            }
            let mut job = text::LayoutJob::simple(name.clone(), bold(16.), TEXT, t.width() - 173.);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            let line = ui.painter().layout_job(job);
            ui.painter()
                .galley(t.left_center() + vec2(13., -line.size().y / 2.), line, TEXT);
            for (j, &c) in cards.iter().enumerate() {
                card(
                    ui,
                    rect(
                        t.right() - 151. + j as f32 * 36.,
                        t.center().y - 20.,
                        29.,
                        40.,
                    ),
                    c,
                );
            }
            if response.on_hover_text(name).clicked() {
                self.warning = book.check().err();
                self.selected = self.warning.is_none().then_some(i);
                ui.ctx().request_discard("Review a saved turn");
            }
        }
        let pages = n.div_ceil(PER_PAGE);
        if pages > 1 {
            let row = a.with_min_y(a.bottom() - 36.);
            if self.page > 0 && button(ui, row.with_max_x(a.left() + 120.), "Previous", None) {
                self.page -= 1;
                self.selected = None;
                ui.ctx().request_discard("Earlier turns");
            } else if self.page + 1 < pages
                && button(ui, row.with_min_x(a.right() - 120.), "Next", None)
            {
                self.page += 1;
                self.selected = None;
                ui.ctx().request_discard("More turns");
            }
            let text = format!("Page {} of {pages}", self.page + 1);
            ui.painter()
                .text(row.center(), Align2::CENTER_CENTER, &text, bold(15.), TEXT);
            readout(ui, row.shrink2(vec2(124., 0.)), "saved turns page", || {
                text.clone()
            });
        }
        if let Some(i) = self.selected {
            let setup = &book.entries[i].study.setup;
            let action = b.with_min_y(b.bottom() - 44.);
            setup.preview(ui, b.with_max_y(action.top() - 16.));
            if button(
                ui,
                action.with_max_x(action.center().x - 6.),
                "Manage",
                None,
            ) {
                self.manage = Some(Manage::new(&book.entries[i].name));
                ui.ctx().request_discard("Manage saved turn");
            }
            if button(
                ui,
                action.with_min_x(action.center().x + 6.),
                "Open turn",
                Some(MINT),
            ) {
                if let Err(e) = book.check() {
                    self.warning = Some(e);
                    self.selected = None;
                } else {
                    *session = Some(setup.clone().open(ui.ctx()));
                }
                ui.ctx().request_discard("Open a saved turn");
            }
        } else {
            let (msg, ink) = if let Some(e) = &self.warning {
                (e.as_str(), CORAL)
            } else if n == 0 {
                (
                    "To keep your first setup, open an example and choose Save before solving both streets.",
                    MUTED,
                )
            } else {
                (
                    "Select a name to review the turn, river bets and solver settings before opening.",
                    MUTED,
                )
            };
            paragraph(ui, b, msg, ink);
            readout(ui, b, "pick turn", || msg.into());
        }
        false
    }
}
