use super::*;
use crate::desktop::store::private::ArchiveFile;
use crate::desktop::workspace::tools::deep::book::{Book, Item};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Record {
    text: String,
    setup: FlopStudy,
}
impl TryFrom<String> for Record {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Ok(Self {
            setup: open::decode(&text)?.setup,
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
        folder: "Flop setups",
        name: "flops.json",
        limit: 2 * 1024 * 1024,
        changed: "Saved flops changed in another window. Reload to see them.",
    };
    fn check_setup(&self) -> Result<(), String> {
        // Every record comes from the same public checks as a pasted flop.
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
        heading(ui, head.left_center(), "Save flop setup", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 159.),
            "Back to setup",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let a = area.with_max_x(area.center().x - 6.);
        let b = area.with_min_x(area.center().x + 6.);
        panel(ui, b);
        let b = b.shrink(24.);
        let item = match &self.item {
            Ok(r) => r,
            Err(e) => {
                paragraph(ui, a, e, CORAL);
                readout(ui, a, "flop save error", || e.clone());
                return false;
            }
        };
        if let Ok(snap) = felt::Snapshot::new(item.setup.clone()) {
            felt::table(ui, a, snap.view(snap.setup.source.example));
        }
        let at = |y| b.min + vec2(0., y);
        let band = |y, h| rect(b.left(), at(y).y, b.width(), h);
        heading(ui, at(10.), "Keep this flop", 20., TEXT);
        let note = "Save the cards, earlier bets and solver settings on this Mac. Find them in Flop lab under Saved flops.";
        paragraph(ui, band(49., 95.), note, TEXT);
        label(ui, at(165.), "Name    ·    Up to 32 characters", 15., MUTED);
        if crate::desktop::fields::named_input(
            ui,
            band(188., 43.),
            "local flop name",
            "Flop setup name",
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
                "Saved on this Mac. Reopen from Flop lab, then Saved flops.",
                MINT,
            ),
            Some(Err(e)) => (e.as_str(), CORAL),
        };
        paragraph(ui, b.with_min_y(at(323.).y), msg, ink);
        readout(ui, b, "save flop", || format!("{note} {msg}"));
        false
    }
}

use crate::desktop::workspace::tools::deep::{Editor, book::MAX};
const PAGE: usize = 6;

pub(super) struct Shelf {
    book: Result<Book<Record>, String>,
    page: usize,
    selected: Option<(usize, felt::Snapshot)>,
    edit: Option<Editor>,
    warning: Option<String>,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            book: Book::load(),
            page: 0,
            selected: None,
            edit: None,
            warning: None,
        }
    }
}
impl Shelf {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
    ) -> Option<Option<felt::Snapshot>> {
        let left = area.with_max_x(area.center().x - 6.);
        let side = area.with_min_x(area.center().x + 6.);
        let b = side.shrink(22.);
        if let Some((index, snap)) = &self.selected
            && let Ok(book) = &mut self.book
        {
            if let Some(edit) = &mut self.edit {
                felt::table(ui, left, snap.view(snap.setup.source.example));
                panel(ui, side);
                let n = book.entries.len();
                if edit.show(ui, head, b, book, *index) {
                    self.edit = None;
                    if n > book.entries.len() {
                        self.selected = None;
                        self.page = self.page.min(book.entries.len().saturating_sub(1) / PAGE);
                    }
                    ui.ctx().request_discard("Finish editing a flop");
                }
                return None;
            }
            heading(ui, head.left_center(), "Saved flop", 22., TEXT);
            if button(
                ui,
                head.with_min_x(head.right() - 155.),
                "Back to list",
                None,
            ) || key(ui, Key::Escape)
            {
                self.selected = None;
                ui.ctx().request_discard("Back to saved flops");
                return None;
            }
            let (r, info) = setup::describe(ui, area, snap);
            let name = &book.entries[*index].name;
            let foot = r.with_min_y(r.bottom() - 44.);
            let line = rect(r.left(), r.top() + 316., r.width(), 77.);
            paragraph(ui, line, name, MINT);
            readout(ui, r, "Saved flop setup", || format!("{name}. {info}"));
            if button(ui, foot.with_max_x(r.center().x - 5.), "Manage", None) {
                self.edit = Some(Editor::new(name));
                ui.ctx().request_discard("Manage this setup");
            } else if button(
                ui,
                foot.with_min_x(r.center().x + 5.),
                "Open flop",
                Some(MINT),
            ) || key(ui, Key::Enter)
            {
                if let Err(e) = book.check() {
                    self.warning = Some(e);
                    self.selected = None;
                    ui.ctx().request_discard("Check saved flops again");
                } else {
                    return Some(self.selected.take().map(|(_, s)| s));
                }
            }
            return None;
        }
        heading(ui, head.left_center(), "Saved flops", 22., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 146.),
            "Back to flop",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(None);
        }
        if button(
            ui,
            rect(head.right() - 282., head.top(), 127., head.height()),
            "Reload",
            None,
        ) {
            *self = Self::default();
            ui.ctx().request_discard("Reload saved flops");
            return None;
        }
        panel(ui, left);
        panel(ui, side);
        let a = left.shrink(20.);
        let book = match &self.book {
            Ok(v) => v,
            Err(e) => {
                paragraph(ui, a, e, CORAL);
                readout(ui, a, "Saved flops error", || e.clone());
                return None;
            }
        };
        let n = book.entries.len();
        let count = format!("On this Mac    ·    {n} of {MAX}");
        heading(ui, a.left_top() + vec2(0., 11.), &count, 18., TEXT);
        readout(ui, a.with_max_y(a.top() + 29.), "Flop count", || {
            count.clone()
        });
        let height = ((a.height() - 84.) / PAGE as f32).min(81.);
        for (i, entry) in book
            .entries
            .iter()
            .enumerate()
            .skip(self.page * PAGE)
            .take(PAGE)
        {
            let row = rect(
                a.left(),
                a.top() + 36. + (i % PAGE) as f32 * height,
                a.width(),
                height - 6.,
            );
            let response = hit(ui, row, ("Saved flop", i));
            let name = &entry.name;
            let d = &entry.study.setup;
            let board = d
                .source
                .board
                .iter()
                .copied()
                .map(chop_solver::cards::card_name)
                .collect::<Vec<_>>()
                .join(" ");
            response.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Review {name}. {board}"))
            });
            let hot = response.hovered() || response.has_focus();
            ui.painter()
                .rect_filled(row, 8, if hot { rgb(31, 57, 70) } else { WELL });
            if response.has_focus() {
                outline(ui, row, 8, MINT);
            }
            let mut job =
                text::LayoutJob::simple(name.clone(), bold(16.), TEXT, row.width() - 143.);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(
                row.left_center() + vec2(12., -galley.size().y / 2.),
                galley,
                TEXT,
            );
            for (j, &c) in d.source.board.iter().enumerate() {
                card(
                    ui,
                    rect(
                        row.right() - 120. + j as f32 * 37.,
                        row.center().y - 20.,
                        29.,
                        40.,
                    ),
                    c,
                );
            }
            if response.on_hover_text(name).clicked() {
                match book.check().and_then(|_| felt::Snapshot::new(d.clone())) {
                    Ok(snap) => self.selected = Some((i, snap)),
                    Err(e) => self.warning = Some(e),
                }
                ui.ctx().request_discard("Review saved flop");
            }
        }
        let pages = n.div_ceil(PAGE);
        if pages > 1 {
            let foot = a.with_min_y(a.bottom() - 36.);
            if self.page > 0 && button(ui, foot.with_max_x(a.left() + 125.), "Previous", None) {
                self.page -= 1;
                ui.ctx().request_discard("Earlier saved flops");
            } else if self.page + 1 < pages
                && button(ui, foot.with_min_x(a.right() - 125.), "Next", None)
            {
                self.page += 1;
                ui.ctx().request_discard("More saved flops");
            }
            let position = format!("Page {} of {pages}", self.page + 1);
            ui.painter().text(
                foot.center(),
                Align2::CENTER_CENTER,
                &position,
                bold(15.),
                TEXT,
            );
            readout(ui, foot, "Flop page", || position.clone());
        }
        let title = if n == 0 {
            "Keep a favorite flop"
        } else {
            "Which flop would you like to study?"
        };
        heading(ui, b.left_top() + vec2(0., 12.), title, 19., TEXT);
        let msg=self.warning.as_deref().unwrap_or(if n==0{"Choose Flop setup, then Save setup. Give the cards and training settings a name to find them here."}else{"Choose a name to review the cards, earlier betting and training settings. Opening replaces the current setup. Check memory before starting a fresh solve."});
        paragraph(
            ui,
            b.with_min_y(b.top() + 52.),
            msg,
            if self.warning.is_some() { CORAL } else { MUTED },
        );
        readout(ui, b, "Saved flop guide", || format!("{title}. {msg}"));
        None
    }
}
