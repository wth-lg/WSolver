//! Only reorder the four summaries. Keep ties in their original deal order.
use super::super::practice::repeating;
use super::values;
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::reports::flops::strategy::Row;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Column {
    Reach,
    Weight,
    First,
    Second,
    Value,
}

#[derive(Default)]
pub(super) struct Order {
    by: Option<(Column, bool)>,
    pub(super) equal: bool,
}

impl Order {
    pub(super) fn weight(&self, n: usize, weighted: f64) -> f64 {
        if self.equal { 1. / n as f64 } else { weighted }
    }
    pub(super) fn mode(&mut self, ui: &Ui, tile: Rect, index: usize, action: &str, value: &str) {
        let equal = index == 1;
        let selected = equal == self.equal;
        let title = if equal {
            "Weight boards equally"
        } else {
            "Weight by reach"
        };
        let b = hit(ui, tile, title);
        b.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                true,
                selected,
                format!("{title}, {action} big blinds {value}"),
            )
        });
        let center = tile.right_bottom() - vec2(22., 26.);
        let col = if b.has_focus() || b.hovered() {
            TEXT
        } else if selected {
            MINT
        } else {
            MUTED
        };
        ui.painter()
            .circle_stroke(center, 7., Stroke::new(1.5, col));
        if selected {
            ui.painter().circle_filled(center, 3.5, col);
        }
        if selected || b.has_focus() || b.hovered() {
            outline(ui, tile, 10, col);
        }
        if !selected && b.clicked() && !repeating(ui) {
            self.equal = equal;
            ui.ctx().request_discard("Change board weighting");
        }
        b.on_hover_text(format!("{title} for the action mix and expected value."));
    }
    pub(super) fn header(
        &mut self,
        ui: &Ui,
        area: Rect,
        column: Column,
        title: &str,
        col: Color32,
    ) {
        let current = self.by.filter(|(c, _)| *c == column);
        let b = hit(ui, area, ("sort cash", title));
        let dir = match current {
            Some((_, true)) => "lowest first",
            Some((_, false)) => "highest first",
            _ => "sort high to low",
        };
        b.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, format!("Sort by {title}, {dir}"))
        });
        if b.has_focus() || b.hovered() {
            outline(ui, area, 6, TEXT);
        }
        right(ui, area.right_center() - vec2(16., 0.), title, 14., col);
        let p = area.right_center() - vec2(7., 0.);
        for low in [true, false] {
            let h = if low { -1. } else { 1. };
            let active = current.is_some_and(|(_, up)| up == low);
            let stroke = Stroke::new(
                if active { 2. } else { 1. },
                if active { TEXT } else { MUTED },
            );
            for x in [-3., 3.] {
                ui.painter()
                    .line_segment([p + vec2(x, 1.5 * h), p + vec2(0., 4.5 * h)], stroke);
            }
        }
        if b.clicked() && !repeating(ui) {
            self.by = match current {
                None => Some((column, false)),
                Some((_, false)) => Some((column, true)),
                Some((_, true)) => None,
            };
            ui.ctx().request_discard("Sort saved boards");
        }
        let next = match current {
            None => "highest first",
            Some((_, false)) => "lowest first",
            _ => "restore deal order",
        };
        b.on_hover_text(format!("Sort by {title} · {next}"));
    }
    pub(super) fn sort(&self, rows: &mut [Row]) {
        let Some((by, ascending)) = self.by else {
            return;
        };
        let score = |r: &Row| {
            let (freq, ev) = values(r)?;
            let reach = r.line_probability?;
            Some(match by {
                Column::Reach => reach,
                Column::Weight if self.equal => 1.,
                Column::Weight => r.flop.probability * reach,
                Column::First => 1. - freq,
                Column::Second => freq,
                Column::Value => ev,
            })
        };
        rows.sort_by(|a, b| match (score(a), score(b)) {
            (Some(x), Some(y)) if ascending => x.total_cmp(&y),
            (Some(x), Some(y)) => y.total_cmp(&x),
            (a, b) => a.is_none().cmp(&b.is_none()),
        });
    }
}
