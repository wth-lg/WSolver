use super::{Holding, cards, pct};
use crate::desktop::paint::*;
use chop_solver::cards::{Card, card_name};
use eframe::egui::*;

pub(super) struct Hand {
    pub cards: [Card; 4],
    pub original: Option<Vec<f64>>,
    pub fixed: Option<Vec<f64>>,
}

const PAGE: usize = 6;

pub(super) struct Hands {
    pub rows: Vec<Hand>,
    pub at: usize,
    page: Option<usize>,
    pub restore: bool,
}

impl Hands {
    pub fn new<M>(hands: &[Holding<'_, M>], at: usize) -> Self {
        Self {
            rows: hands
                .iter()
                .map(|h| Hand {
                    cards: h.combo.cards,
                    original: (h.share > 0.).then(|| h.policy.to_vec()),
                    fixed: None,
                })
                .collect(),
            at,
            page: None,
            restore: false,
        }
    }

    pub fn count(&self) -> usize {
        self.rows.iter().filter(|h| h.fixed.is_some()).count()
    }

    pub fn open(&mut self) {
        self.page = Some(self.at / PAGE);
    }

    pub fn dialog(&mut self, ctx: &Context, names: &[String]) -> bool {
        let Some(page) = self.page else { return false };
        let modal = Modal::new(Id::unique("Omaha hands to lock"))
            .frame(Frame::new().fill(PANEL).inner_margin(22).corner_radius(16))
            .show(ctx, |ui| self.list(ui, names, page));
        if modal.should_close() || modal.inner {
            self.page = None;
            self.restore = true;
            ctx.request_discard("Return to the selected hand");
        }
        true
    }

    fn list(&mut self, ui: &mut Ui, names: &[String], page: usize) -> bool {
        let count = self.rows.len();
        let shown = count.min(PAGE);
        let (_, r) = ui.allocate_space(vec2(624., 144. + shown as f32 * 54.));
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 12.), "Choose a hand", 22., TEXT);
        right(
            ui,
            pos2(r.right(), y + 12.),
            format!("{} of {count} fixed", self.count()),
            15.,
            MINT,
        );
        let guide = "Select a hand to edit. The other hands keep their settings.";
        label(ui, pos2(x, y + 43.), guide, 14., MUTED);
        readout(ui, r.with_max_y(y + 54.), "Hands guide", || {
            format!("{} of {count} hands fixed. {guide}", self.count())
        });
        let column = (r.width() - 148.) / names.len() as f32;
        let end = |k: usize| x + 135. + column * (k + 1) as f32;
        for (i, name) in names.iter().enumerate() {
            right(
                ui,
                pos2(end(i), y + 73.),
                name.split("  ·").next().unwrap(),
                13.,
                MUTED,
            );
        }

        for (i, h) in self.rows.iter().enumerate().skip(PAGE * page).take(PAGE) {
            let row = rect(x, y + 88. + (i % PAGE) as f32 * 54., r.width(), 48.);
            let b = hit(ui, row, ("Pick lock", i));
            let active = i == self.at;
            let desc = if let Some(mix) = &h.fixed {
                names
                    .iter()
                    .zip(mix)
                    .map(|(s, &p)| format!("{s} {}", pct(p)))
                    .collect::<Vec<_>>()
                    .join(". ")
            } else {
                "Free to adjust".into()
            };
            let short = h.cards.map(card_name).concat();
            b.widget_info(|| {
                WidgetInfo::selected(Role::Button, b.enabled(), active, format!("Edit {short}"))
            });
            ui.ctx().accesskit_node_builder(b.id, |n| {
                n.set_description(format!("{}. {desc}.", card_names(&h.cards)))
            });
            let color = if active { MINT } else { TEXT };
            ui.painter()
                .rect_filled(row, 8, if active { rgb(23, 57, 61) } else { WELL });
            outline(
                ui,
                row,
                8,
                if b.hovered() || b.has_focus() {
                    TEXT
                } else if active {
                    MINT
                } else {
                    LINE
                },
            );
            cards(ui, row.min + vec2(9., 7.), 25., &h.cards, &[]);
            if let Some(mix) = &h.fixed {
                for (j, &p) in mix.iter().enumerate() {
                    right(
                        ui,
                        pos2(end(j), row.center().y),
                        pct(p),
                        15.,
                        if p > 0. { color } else { MUTED },
                    );
                }
            } else {
                right(ui, row.right_center() - vec2(13., 0.), desc, 14., MUTED);
            }
            if b.clicked() {
                self.at = i;
                return true;
            }
        }
        let foot = r.bottom() - 38.;
        if count > PAGE {
            let pages = count.div_ceil(PAGE);
            label(
                ui,
                pos2(x, foot + 19.),
                format!("Page {} of {pages}", page + 1),
                14.,
                MUTED,
            );
            for (offset, name, next) in [
                (115., "Previous", (page + pages - 1) % pages),
                (233., "Next", (page + 1) % pages),
            ] {
                if button(ui, rect(x + offset, foot, 108., 38.), name, None) {
                    self.page = Some(next);
                    ui.ctx().request_discard("Browse more hands");
                }
            }
        }
        button(ui, rect(r.right() - 120., foot, 120., 38.), "Close", None)
    }
}
