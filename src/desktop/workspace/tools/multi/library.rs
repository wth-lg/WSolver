mod disk;
mod share;
use super::*;
use crate::desktop::{deal, fields};
use disk::Book;

const PAGE: usize = 5;
pub(super) enum Exit {
    Back,
    Review(usize),
    Import(Box<Study>),
}
pub(super) struct Shelf {
    share: Option<share::Transfer>,
    book: Option<Book>,
    page: usize,
    name: String,
    remove: Option<usize>,
    message: Option<(String, Color32)>,
}

impl Shelf {
    pub fn load() -> Self {
        let (book, message) = match Book::load() {
            Ok(b) => (Some(b), None),
            Err(e) => (None, Some((e, CORAL))),
        };
        Self {
            share: None,
            book,
            name: String::new(),
            page: 0,
            remove: None,
            message,
        }
    }

    pub fn get(&self, i: usize) -> &Study {
        &self.book.as_ref().unwrap().entries[i].study
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, s: &Study) -> Option<Exit> {
        if let Some(t) = &mut self.share {
            let ui = &mut ui.new_child(UiBuilder::new().id_salt("share").max_rect(body));
            if let Some(done) = t.show(ui, body, gap, s) {
                if let Some(study) = done {
                    return Some(Exit::Import(study));
                }
                self.share = None;
                ui.ctx().request_discard("Back to the setup list");
            }
            return None;
        }
        let left = body.with_max_x(body.left() + (body.width() * 0.37).clamp(336., 434.));
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let l = left.shrink(20.);
        let r = right.shrink(20.);
        let x = l.left();
        let y = l.top();
        heading(ui, pos2(x, y + 16.), "Save this setup", 22., TEXT);
        let board = parse_board(&s.board).unwrap();
        for (i, &c) in board.iter().enumerate() {
            card(ui, rect(x + i as f32 * 55., y + 51., 48., 66.), c);
        }
        let pot = format!("Pot {} bb    ·    Button at seat {}", s.pot_bb, s.button);
        label(ui, pos2(x, y + 142.), &pot, 15., TEXT);
        let info = "Keep the cards, players, bet sizes and solver settings on this Mac. Solve again to generate a strategy.";
        let help = rect(x, y + 162., l.width(), 83.);
        paragraph(ui, help, info, MUTED);
        readout(ui, l.with_max_y(help.bottom()), "current", || {
            format!("{pot}. {}. {info}", card_names(&board))
        });
        if button(ui, rect(x, l.bottom() - 39., 124., 39.), "Close list", None) {
            return Some(Exit::Back);
        }
        if button(
            ui,
            rect(l.right() - 167., l.bottom() - 39., 167., 39.),
            "Copy or paste",
            None,
        ) {
            self.remove = None;
            self.share = Some(share::Transfer::default());
            ui.ctx().request_discard("Copy or paste a setup");
        }
        if button(
            ui,
            rect(r.right() - 104., r.top(), 104., 35.),
            "Reload",
            None,
        ) {
            let name = std::mem::take(&mut self.name);
            *self = Self::load();
            self.name = name;
            ui.ctx().request_discard("Reload saved three-way setups");
        }
        heading(ui, r.left_top() + vec2(0., 16.), "Saved setups", 22., TEXT);
        if let Some(book) = &mut self.book {
            label(ui, pos2(x, y + 255.), "Name this setup", 14., MUTED);
            if fields::named_input(
                ui,
                rect(x, y + 273., l.width(), 39.),
                "three name",
                "Name this setup",
                &mut self.name,
                false,
            ) {
                self.message = None;
            }
            if button(
                ui,
                rect(x, y + 322., l.width(), 40.),
                "Save a copy",
                Some(MINT),
            ) {
                self.message = Some(match book.insert(&self.name, s) {
                    Ok(()) => {
                        self.name.clear();
                        self.page = 0;
                        self.remove = None;
                        ("Saved on this Mac.".into(), MINT)
                    }
                    Err(e) => (e, CORAL),
                });
                ui.ctx().request_discard("Save a three-way setup");
            }
        }
        if let Some((text, color)) = &self.message {
            let bounds = rect(x, y + 376., l.width(), 78.);
            paragraph(ui, bounds, text, *color);
            readout(ui, bounds, "save status", || text.clone());
        }
        self.list(ui, r.with_min_y(r.top() + 56.))
    }

    fn list(&mut self, ui: &Ui, r: Rect) -> Option<Exit> {
        let book = self.book.as_mut()?;
        let count = book.entries.len();
        if count == 0 {
            let hint = "Your saved setups will appear here. Give the current setup a name to keep it for later.";
            paragraph(ui, r, hint, MUTED);
            readout(ui, r, "empty", || hint.into());
            return None;
        }
        let step = ((r.height() - 60.) / PAGE as f32).min(93.);
        let pages = count.div_ceil(PAGE);
        self.page = self.page.min(pages - 1);
        let start = self.page * PAGE;
        for i in start..(start + PAGE).min(count) {
            let e = &book.entries[i];
            let row = rect(
                r.left(),
                r.top() + (i - start) as f32 * step,
                r.width(),
                step - 6.,
            );
            ui.painter().rect_filled(row, 9, WELL);
            let y = row.center().y;
            let text = rect(row.left() + 14., y - 24., row.width() - 264., 22.);
            let detail = format!("{}    ·    {} bb", e.study.board, e.study.pot_bb);
            deal::fit(ui, text, &e.name, 16., TEXT);
            deal::fit(ui, text.translate(vec2(0., 24.)), &detail, 14., MUTED);
            readout(ui, text.expand2(vec2(0., 10.)), ("stored", i), || {
                format!("{}. Board and pot {detail}", e.name)
            });
            let action = |x, w, label: &str, col| {
                let b = keyed_button(
                    ui,
                    rect(row.right() - x, y - 18., w, 36.),
                    label,
                    col,
                    ("three list", i, label),
                );
                b.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, b.enabled(), format!("{label} {}", e.name))
                });
                b.clicked()
            };
            if self.remove == Some(i) {
                if action(226., 77., "Keep", None) {
                    self.remove = None;
                } else if action(141., 129., "Remove now", Some(CORAL)) {
                    self.message = Some(match book.remove(i) {
                        Ok(()) => ("Copy removed.".into(), MINT),
                        Err(e) => (e, CORAL),
                    });
                    self.remove = None;
                    ui.ctx().request_discard("Update the saved list");
                    break;
                }
            } else {
                if action(226., 115., "Review", Some(BLUE)) {
                    return Some(Exit::Review(i));
                }
                if action(103., 91., "Remove", None) {
                    self.remove = Some(i);
                    self.message = None;
                    ui.ctx().request_discard("Confirm removal");
                }
            }
        }
        let y = r.bottom() - 36.;
        let status = format!(
            "{count} of {} saved    ·    Page {} of {pages}",
            disk::MAX,
            self.page + 1
        );
        label(ui, pos2(r.left(), y + 18.), &status, 14., MUTED);
        readout(
            ui,
            rect(r.left(), y, r.width() - 222., 36.),
            "count",
            || status.clone(),
        );
        if self.page > 0 && button(ui, rect(r.right() - 210., y, 100., 36.), "Previous", None) {
            self.page -= 1;
            self.remove = None;
        }
        if self.page + 1 < pages && button(ui, rect(r.right() - 100., y, 100., 36.), "Next", None) {
            self.page += 1;
            self.remove = None;
        }
        None
    }
}
