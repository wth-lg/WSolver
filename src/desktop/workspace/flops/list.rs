mod suggest;

use super::{Data, filters::texture};
use crate::desktop::paint::*;
use chop_solver::cards::Card;
use eframe::egui::*;
use wsolver::reports::flops::{Flop, strategy::MAX_BOARDS};

#[derive(Default)]
pub(super) struct List {
    pub selected: Vec<usize>,
    review: bool,
    reset_scroll: bool,
    preview: Option<Vec<usize>>,
    undo: Vec<usize>,
}

pub(super) fn percent(p: f64) -> String {
    let value = p * 100.;
    if p == 0. {
        "0%".into()
    } else if value < 0.000001 {
        format!("{value:.3e}%")
    } else if p < 1. && value >= 99.99999995 {
        ">99.9999999%".into()
    } else {
        let digits = if value < 0.0001 { 9 } else { 7 };
        let s = format!("{value:.digits$}");
        format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
    }
}

impl List {
    pub fn browse(&mut self) {
        self.preview = None;
        self.undo.clear();
        self.review = false;
        self.reset_scroll = true;
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, data: &Data, busy: bool) -> Option<[Card; 3]> {
        panel(ui, r);
        let inner = r.shrink(16.);
        let p = inner.min;
        let end = inner.right();
        let cat = &data.catalog;
        let count = self.selected.len();
        let mass: f64 = self
            .selected
            .iter()
            .map(|&i| cat.boards[i].probability)
            .sum();
        let picked = percent(mass);
        let browse = rect(p.x, p.y, 94., 34.);
        let review = rect(p.x + 102., p.y, 155., 34.);
        let title = format!("Selected  {count} / {MAX_BOARDS}");
        if button(ui, browse, "Browse", (!self.review).then_some(MINT)) {
            self.browse();
        }
        if button(ui, review, &title, self.review.then_some(MINT)) {
            self.review = true;
            self.reset_scroll = true;
        }
        self.suggest(ui, rect(p.x + 265., p.y, 131., 34.), data, mass);
        let at = pos2(end - 76., p.y + 17.);
        right(ui, at, format!("{picked} selected"), 14., MINT);
        if count > 0 && button(ui, rect(end - 64., p.y, 64., 34.), "Clear", None) {
            self.selected.clear();
            self.undo.clear();
            ui.ctx().request_discard("Clear selected flops");
        }

        self.footer(ui, inner);
        let hits = &data.hits;
        let (ids, coverage, blocked) = if self.review {
            (
                &self.selected,
                picked,
                self.selected
                    .iter()
                    .filter(|&&i| cat.boards[i].mass == 0.)
                    .count(),
            )
        } else {
            (&hits.ids, percent(hits.coverage), hits.blocked)
        };
        let n = ids.len();
        let total = if n >= 1000 {
            format!("{},{:03}", n / 1000, n % 1000)
        } else {
            n.to_string()
        };
        let noun = if n == 1 { "flop" } else { "flops" };
        heading(ui, p + vec2(0., 64.), format!("{total} {noun}"), 20., TEXT);
        let deals = cat.deals;
        let suffix = if deals == 1 { "" } else { "s" };
        let stats = format!("{blocked} blocked   ·   {deals} legal pair{suffix}");
        label(ui, p + vec2(145., 65.), stats, 14., MUTED);
        let chance = format!("{coverage} of all deals");
        right(ui, pos2(end, p.y + 65.), chance, 14., TEXT);
        ui.painter()
            .hline(inner.x_range(), p.y + 87., Stroke::new(1., LINE));
        if ids.is_empty() {
            let text = if self.review {
                "Pick a flop in Browse to add it here."
            } else {
                hits.error
                    .as_deref()
                    .unwrap_or("No matching flops. Reset the filters or change the cards.")
            };
            let invalid = hits.error.is_some() && !self.review;
            let color = if invalid { GOLD } else { MUTED };
            heading(ui, p + vec2(8., 126.), text, 16., color);
            return None;
        }

        let w = inner.width() - 12.;
        let shape = 0.19 * w;
        let live = 0.415 * w;
        let chance = w - 181.;
        for (x, title) in [(6., "FLOP"), (shape, "TEXTURE"), (live, "LIVE WEIGHT")] {
            heading(ui, p + vec2(x, 108.), title, 11., MUTED);
        }
        right(ui, p + vec2(chance, 108.), "CHANCE", 11., MUTED);
        let area = inner
            .with_min_y(p.y + 124.)
            .with_max_y(inner.bottom() - 29.);
        let rows = ((area.height() + 4.) / 60.).floor().max(1.);
        let step = ((area.height() + 4.) / rows).floor();
        let height = step - 4.;
        let area = area.with_max_y(area.top() + step * rows - 4.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(area).id_salt("physical flops"));
        child.spacing_mut().item_spacing.y = 4.;
        child.spacing_mut().scroll.floating = false;
        child.spacing_mut().scroll.bar_width = 7.;
        child.shrink_clip_rect(area);
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
        if std::mem::take(&mut self.reset_scroll) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let mut toggle = None;
        let mut open = None;
        scroll.show_rows(&mut child, height, n, |ui, visible| {
            for index in visible {
                let id = ids[index];
                let f = &cat.boards[id];
                let picked = self.selected.contains(&id);
                let (_, tile) = ui.allocate_space(vec2(w, height));
                let row = ui.new_child(UiBuilder::new().id_salt(f.cards).max_rect(tile));
                let at = tile.left_center();
                if picked {
                    ui.painter().rect_filled(tile, 8, rgb(26, 48, 56));
                } else if index % 2 == 1 {
                    ui.painter().rect_filled(tile, 8, WELL);
                }
                paint_board(&row, tile, f);
                let (pair, suits) = texture(f);
                heading(ui, at + vec2(shape, -9.), pair, 14., TEXT);
                label(ui, at + vec2(shape, 10.), suits, 13., MUTED);
                let ratio = f.mass / cat.mass;
                let weight = if ratio > 0. && ratio < 0.001 {
                    "<0.1%".into()
                } else {
                    format!("{:.1}%", ratio * 100.)
                };
                label(ui, at + vec2(live, -8.), weight, 14., TEXT);
                let bar = rect(at.x + live, at.y + 8., 72., 5.);
                ui.painter().rect_filled(bar, 2, LINE);
                let fill = bar.with_max_x(bar.left() + ratio as f32 * bar.width());
                ui.painter().rect_filled(fill, 2, BLUE);
                right(ui, at + vec2(chance, 0.), percent(f.probability), 14., TEXT);
                let pick = rect(tile.right() - 165., at.y - 16., 72., 32.);
                if !picked && count == MAX_BOARDS {
                    label(ui, pick.left_center(), "List full", 13., GOLD);
                } else if button(&row, pick, if picked { "Remove" } else { "Pick" }, None) {
                    toggle = Some(id);
                }
                let launch = rect(tile.right() - 85., at.y - 16., 79., 32.);
                if f.mass == 0. || busy {
                    let status = if f.mass == 0. { "Blocked" } else { "Busy" };
                    heading(ui, launch.left_center() + vec2(8., 0.), status, 14., GOLD);
                } else if button(&row, launch, "Open", Some(MINT)) {
                    open = Some(f.cards);
                }
            }
        });
        if let Some(id) = toggle {
            self.undo.clear();
            if let Some(i) = self.selected.iter().position(|&v| v == id) {
                self.selected.remove(i);
            } else {
                self.selected.push(id);
            }
            ui.ctx().request_discard("Update physical flop selection");
        }
        let hint = "Live weight is the share of weighted hand pairs compatible with the flop.";
        label(ui, inner.left_bottom() - vec2(0., 6.), hint, 13., MUTED);
        open
    }
}

pub(super) fn paint_board(ui: &Ui, r: Rect, f: &Flop) {
    let h = (r.height() - 14.).min(r.width() * 0.071);
    let w = h * 0.68;
    for (i, &c) in f.cards.iter().enumerate() {
        let x = r.left() + 6. + i as f32 * (w + 4.);
        card(ui, rect(x, r.center().y - h / 2. - 1., w, h), c);
    }
}
