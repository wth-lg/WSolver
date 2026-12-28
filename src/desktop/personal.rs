//! Personal river drills own their draft and saved progress independently of Study.
mod draft;
mod library;
mod play;
mod result;
use super::{
    model::display_chips as chips,
    paint::*,
    store::sets::{self, Action, Book, Error, Ticket, View},
};
use eframe::egui::{self, *};
use wsolver::play::retry::{Comparison, Drill, Question, Seat};

#[derive(Clone, Copy)]
enum Page {
    List,
    Draft,
    Run(usize),
    Delete(usize),
    Restart(usize),
    Discard,
}

#[derive(Default)]
pub(super) struct Panel {
    page: Option<Page>,
    book: Option<Book>,
    draft: Vec<Drill>,
    name: String,
    offset: usize,
    error: Option<Error>,
    notice: Option<String>,
    first: bool,
    generation: u64,
    from_study: bool,
}

enum Intent {
    Close,
    Open(Page),
    Reload,
    Remove(usize),
    Discard,
    Save,
    Edit(usize, Ticket, Action),
}

impl Panel {
    pub(super) fn keep_button(&mut self, ui: &Ui, r: Rect) -> bool {
        let b = control(
            ui,
            r,
            "Keep hand",
            false,
            std::mem::take(&mut self.from_study),
        );
        let hint = "Add this exact river hand to a Personal drills draft. Nothing is saved until you confirm.";
        ui.ctx()
            .accesskit_node_builder(b.id, |n| n.set_description(hint));
        b.on_hover_text(hint).clicked()
    }

    pub(super) fn keep(&mut self, selection: Result<Drill, String>) {
        self.from_study = true;
        self.open(Page::Draft);
        match selection.and_then(|item| self.add(item)) {
            Ok(()) => self.offset = library::last_page(self.draft.len()),
            Err(msg) => self.notice = Some(msg),
        }
    }

    fn add(&mut self, item: Drill) -> Result<(), String> {
        for (i, existing) in self.draft.iter().enumerate() {
            let number = i + 1;
            match existing.compare(&item) {
                Comparison::Duplicate => {
                    return Err(format!("This hand is already question {number}."));
                }
                Comparison::ChangedPrices => {
                    return Err(format!(
                        "Question {number} uses different prices or a different model. Remove it first to replace it."
                    ));
                }
                Comparison::Different => {}
            }
        }
        if self.draft.len() >= sets::QUESTIONS {
            return Err(message(&Error::Count).into());
        }
        self.draft.push(item);
        Ok(())
    }

    pub(super) fn browse(&mut self) {
        self.open(Page::List);
    }

    fn open(&mut self, page: Page) {
        self.page = Some(page);
        self.first = true;
        self.offset = 0;
        self.error = None;
        self.notice = None;
        self.book = match Book::load() {
            Ok(book) => Some(book),
            Err(e) => {
                self.error = Some(e);
                None
            }
        };
    }

    fn handle(&mut self, event: Intent) -> Result<(), Error> {
        self.first = true;
        self.notice = None;
        if self.book.is_some() {
            self.error = None;
        }
        self.page = Some(match event {
            Intent::Close => {
                self.page = None;
                self.book = None;
                return Ok(());
            }
            Intent::Reload => {
                if matches!(self.page, Some(Page::Draft)) {
                    self.open(Page::Draft)
                } else {
                    self.browse()
                }
                return Ok(());
            }
            Intent::Open(page) => page,
            Intent::Discard => {
                self.draft.clear();
                self.name.clear();
                Page::List
            }
            Intent::Remove(i) => {
                self.draft.remove(i);
                self.offset = self.offset.min(library::last_page(self.draft.len()));
                Page::Draft
            }
            Intent::Save => {
                let book = self.book.as_mut().ok_or(Error::Access)?;
                book.create(&self.name, &self.draft, &false.into())?;
                self.offset = library::last_page(book.entries().count());
                self.name.clear();
                self.draft.clear();
                Page::List
            }
            Intent::Edit(i, ticket, op) => {
                let deleting = matches!(op, Action::Delete);
                let book = self.book.as_mut().ok_or(Error::Access)?;
                book.apply(ticket, op, &false.into())?;
                if deleting {
                    self.offset = self.offset.min(library::last_page(book.entries().count()));
                    Page::List
                } else {
                    Page::Run(i)
                }
            }
        });
        Ok(())
    }

    pub(super) fn show(&mut self, ui: &mut Ui) -> bool {
        let Some(page) = self.page else { return false };
        // One activation per visit, including delayed accessibility clicks.
        let first = std::mem::take(&mut self.first);
        if first {
            self.generation = ui.ctx().cumulative_pass_nr();
        }
        ui.input_mut(|i| {
            i.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Enter | Key::Space | Key::Escape,
                        repeat: true,
                        ..
                    }
                )
            })
        });
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0, BG);
        let outer = Rect::from_center_size(
            screen.center(),
            (screen.size() - vec2(56., 48.)).min(vec2(980., 684.)),
        );
        panel(ui, outer);
        let r = outer.shrink(26.);
        let ui = &mut ui.new_child(
            UiBuilder::new()
                .id_salt(("personal", self.generation))
                .max_rect(r),
        );
        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
            n.set_modal();
            n.set_label("Personal drills");
        });
        let (back, label) = match page {
            Page::List | Page::Draft => (Intent::Close, "Close"),
            Page::Run(_) => (Intent::Open(Page::List), "My sets"),
            Page::Delete(_) => (Intent::Open(Page::List), "Cancel"),
            Page::Restart(i) => (Intent::Open(Page::Run(i)), "Cancel"),
            Page::Discard => (Intent::Open(Page::Draft), "Cancel"),
        };
        let cancel = matches!(page, Page::Delete(_) | Page::Restart(_) | Page::Discard)
            || matches!(page, Page::List)
                && self
                    .book
                    .as_ref()
                    .is_none_or(|b| b.entries().next().is_none());
        let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let close = control(
            ui,
            rect(r.right() - 110., r.top(), 110., 36.),
            label,
            false,
            first && cancel,
        );
        let body = r.with_max_y(r.bottom() - 55.);
        let mut event = match page {
            Page::Draft => self.edit(ui, body, first),
            Page::List => self.list(ui, body, first),
            Page::Discard => library::confirm(
                ui,
                body,
                "Discard this draft?",
                "Unsaved questions will be removed.",
                "Discard",
                Intent::Discard,
            ),
            _ => self.play(ui, body, page, first),
        };
        let y = r.bottom() - 17.;
        ui.painter()
            .hline(r.x_range(), y - 25., Stroke::new(1., LINE));
        if let Some(error) = self.error.as_ref().map(message).or(self.notice.as_deref()) {
            text(ui, pos2(r.left(), y), error, 14., GOLD);
            let reload =
                self.book.is_none() || matches!(self.error, Some(Error::Access | Error::Stale));
            if reload
                && control(
                    ui,
                    rect(r.right() - 104., y - 17., 104., 34.),
                    "Reload",
                    false,
                    first,
                )
                .clicked()
            {
                event = Some(Intent::Reload);
            }
        } else {
            let hint = if matches!(page, Page::Draft) {
                "Unsaved drafts last until you quit. Reopen this one from Personal drills in Find."
            } else {
                "Progress stays on this Mac. Personal drills leave Practice history unchanged."
            };
            text(ui, pos2(r.left(), y), hint, 14., MUTED);
            right(ui, pos2(r.right(), y), format!("Esc   {label}"), 14., MUTED);
        }
        if close.clicked() || escape {
            event = Some(back);
        }
        if !first && let Some(event) = event {
            if let Err(e) = self.handle(event) {
                self.error = Some(e);
            }
            ui.input_mut(|i| i.events.clear());
            ui.ctx().request_discard("Change personal drill view");
        }
        true
    }
}

fn control(ui: &Ui, r: Rect, name: &str, primary: bool, focus: bool) -> Response {
    let b = button_response(ui, r, name, primary.then_some(MINT));
    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    if focus {
        b.request_focus();
    }
    b
}

fn text(ui: &Ui, p: Pos2, s: impl ToString, size: f32, col: Color32) {
    let s = s.to_string();
    let r = ui.painter().text(
        p,
        Align2::LEFT_CENTER,
        &s,
        if size >= 18. {
            bold(size)
        } else {
            FontId::proportional(size)
        },
        col,
    );
    readout(ui, r, ("drill", p.x as i32, p.y as i32), || s.clone());
}

fn message(e: &Error) -> &'static str {
    match e {
        Error::Access => {
            "Couldn’t access private drills. Check permissions and free space, then reload."
        }
        Error::Busy => "Another window is saving. Try again in a moment.",
        Error::Stale => {
            "Drills changed in another window. Reload before continuing. Your change wasn’t saved."
        }
        Error::Name => "Use 1–32 characters with no spaces at the ends or line breaks.",
        Error::NameTaken => "This name is taken. Choose a different name.",
        Error::Full => "All 16 sets are in use. Delete one to save another.",
        Error::Count => "Keep 1–20 questions per set.",
        Error::Version => "This file needs a different version of WSolver.",
        Error::Cancelled => "Save cancelled. Nothing changed.",
        Error::NoMisses => "There are no missed questions to retry.",
        Error::Phase
        | Error::Column
        | Error::Invalid
        | Error::Duplicate { .. }
        | Error::ChangedPrices { .. } => "Couldn’t validate these drills. The file is unchanged.",
    }
}
