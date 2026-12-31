use super::super::share::local::{
    book::{Book, Item, MAX},
    edit::Editor,
};
use super::{open::Input, *};
use crate::desktop::store::private::ArchiveFile;
use serde::{Deserialize, Serialize};
use wsolver::table::external::board::BoardStudy;

const COUNT: usize = 6;

#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Record {
    text: String,
    input: Input,
}
impl TryFrom<String> for Record {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Ok(Self {
            input: Input::check(&text)?,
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
        folder: "Board setups",
        name: "boards.json",
        limit: 1024 * 1024,
        changed: "Saved boards changed in another window. Reload to see them.",
    };
    fn check_setup(&self) -> Result<(), String> {
        // Deserialization already checked the cards, line and work limits.
        Ok(())
    }
}

pub(super) fn save(name: &str, text: &str) -> Result<(), String> {
    Book::load()?.save(name, Record::try_from(text.to_owned())?)
}

pub(super) struct Shelf {
    book: Result<Book<Record>, String>,
    page: usize,
    index: Option<usize>,
    edit: Option<Editor>,
    notice: Option<String>,
}
impl Default for Shelf {
    fn default() -> Self {
        Self {
            book: Book::load(),
            page: 0,
            index: None,
            edit: None,
            notice: None,
        }
    }
}

impl Shelf {
    pub(super) fn deselect(&mut self) {
        self.index = None;
    }
    pub(super) fn editing(&self) -> bool {
        self.edit.is_some()
    }
    pub(super) fn selection(&mut self, ui: &Ui, row: Rect) -> bool {
        let (Some(i), Ok(book)) = (self.index, &self.book) else {
            return false;
        };
        if button(ui, row.with_min_x(row.center().x + 5.), "Manage", None) {
            self.edit = Some(Editor::new(&book.entries[i].name));
            ui.ctx().request_discard("Manage a saved board");
        }
        true
    }

    pub(super) fn manage(&mut self, ui: &mut Ui, head: Rect, b: Rect, data: &BoardStudy) -> bool {
        let mid = b.left() + b.width() * 0.56;
        let left = b.with_max_x(mid - 6.);
        let right = b.with_min_x(mid + 6.);
        panel(ui, left);
        panel(ui, right);
        transfer::summary(ui, left.shrink(22.), data);
        let book = self.book.as_mut().unwrap();
        let n = book.entries.len();
        if self
            .edit
            .as_mut()
            .unwrap()
            .show(ui, head, right.shrink(22.), book, self.index.unwrap())
        {
            self.edit = None;
            ui.ctx().request_discard("Return to saved boards");
            if n != book.entries.len() {
                self.index = None;
                self.page = self.page.min(book.entries.len().saturating_sub(1) / COUNT);
                return true;
            }
        }
        false
    }

    pub(super) fn show(&mut self, ui: &Ui, b: Rect) -> Option<Input> {
        let top = b.with_max_y(b.top() + 34.);
        if button(ui, top.with_min_x(b.right() - 105.), "Reload", None) {
            *self = Self::default();
            ui.ctx().request_discard("Reload board setups");
            return None;
        }
        let book = match &self.book {
            Ok(book) => book,
            Err(e) => {
                let r = b.with_min_y(b.top() + 65.);
                paragraph(ui, r, e, CORAL);
                readout(ui, r, "saved board issue", || e.clone());
                return None;
            }
        };
        let n = book.entries.len();
        let title = format!("Saved boards    ·    {n} of {MAX}");
        heading(ui, top.left_center(), &title, 18., TEXT);
        readout(ui, top.with_max_x(b.right() - 115.), "board count", || {
            title.clone()
        });
        if n == 0 || self.notice.is_some() {
            let r = b.with_min_y(b.top() + 66.);
            let (msg, ink) = if let Some(e) = &self.notice {
                (e.as_str(), CORAL)
            } else {
                (
                    "From a flop, turn or river decision, choose Review line, then Board setup. Save a name to see it here or copy the board setup. Paste that text here.",
                    MUTED,
                )
            };
            paragraph(ui, r, msg, ink);
            readout(ui, r, "saved boards", || msg.into());
            return None;
        }
        let step = ((b.height() - 99.) / COUNT as f32).min(84.);
        for (j, e) in book
            .entries
            .iter()
            .enumerate()
            .skip(COUNT * self.page)
            .take(COUNT)
        {
            let t = rect(
                b.left(),
                b.top() + 49. + step * (j % COUNT) as f32,
                b.width(),
                step - 6.,
            );
            let response = hit(ui, t, ("saved board", j));
            let d = &e.study.input.data;
            let name = &e.name;
            let cards = card_names(&d.board);
            response.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Review {name}. {cards}"))
            });
            let hot = response.hovered() || response.has_focus();
            ui.painter()
                .rect_filled(t, 9, if hot { rgb(34, 52, 68) } else { WELL });
            if response.has_focus() {
                outline(ui, t, 9, MINT);
            }
            let mut job = text::LayoutJob::simple(name.clone(), bold(16.), TEXT, t.width() - 234.);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            let line = ui.painter().layout_job(job);
            ui.painter().galley(
                t.left_center() + vec2(12., -line.size().y / 2. - 9.),
                line,
                TEXT,
            );
            let street = ["Flop", "Turn", "River"][d.rounds.len() - 1];
            label(
                ui,
                t.left_center() + vec2(12., 11.),
                format!("{} seats    ·    {street}", d.preflop.game.stacks.len()),
                14.,
                MUTED,
            );
            for (k, &c) in d.board.iter().enumerate() {
                card(
                    ui,
                    rect(
                        t.right() - 205. + k as f32 * 37.,
                        t.center().y - 20.,
                        30.,
                        40.,
                    ),
                    c,
                );
            }
            if response.on_hover_text(name).clicked() {
                if let Err(e) = book.check() {
                    self.notice = Some(e);
                } else {
                    self.index = Some(j);
                    return Some(e.study.input.clone());
                }
                ui.ctx().request_discard("Check for changes");
            }
        }
        let pages = n.div_ceil(COUNT);
        if pages > 1 {
            let row = b.with_min_y(b.bottom() - 36.);
            if self.page > 0 && button(ui, row.with_max_x(b.left() + 120.), "Previous", None) {
                self.page -= 1;
                ui.ctx().request_discard("Earlier boards");
            }
            if self.page + 1 < pages && button(ui, row.with_min_x(b.right() - 120.), "Next", None) {
                self.page += 1;
                ui.ctx().request_discard("More boards");
            }
            let text = format!("Page {} of {pages}", self.page + 1);
            ui.painter()
                .text(row.center(), Align2::CENTER_CENTER, &text, bold(15.), TEXT);
            readout(ui, row.shrink2(vec2(124., 0.)), "board page", || {
                text.clone()
            });
        }
        None
    }
}
