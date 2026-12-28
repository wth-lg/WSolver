//! Setup disclosure changes the panes around the current decision, never the solve.
use super::*;

impl Session {
    pub(in crate::desktop) fn focused(&self, ui: &Ui) -> bool {
        !self.setup_open.unwrap_or(ui.max_rect().width() >= 1150.)
    }

    pub(in crate::desktop) fn disclosure(&mut self, ui: &Ui, body: Rect) -> bool {
        let focused = self.focused(ui);
        let area = rect(body.left(), body.top() - 1., 108., 29.);
        let title = if focused { "Show setup" } else { "Hide setup" };
        let response = hit(ui, area, "Study setup");
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
        let hot = response.hovered() || response.has_focus();
        ui.painter().rect_filled(area, 8, rgb(26, 55, 60));
        outline(ui, area, 8, if hot { TEXT } else { MINT });
        ui.painter()
            .text(area.center(), Align2::CENTER_CENTER, title, bold(14.), MINT);
        let clicked = response.clicked();
        if clicked {
            self.setup_open = Some(focused);
            ui.ctx().request_discard("Resize Study panes");
        }
        response.on_hover_text("Show or hide the board editor, ranges and solve controls.");
        clicked
    }
}

pub(in crate::desktop) fn panes(main: Rect, gap: f32, focused: bool) -> (Rect, Rect) {
    let fraction = if focused { 0.32 } else { 0.35 };
    let detail = main.with_min_x(main.right() - (main.width() * fraction).clamp(286., 376.));
    (main.with_max_x(detail.left() - gap), detail)
}

pub(in crate::desktop) fn inner(grid: Rect, gap: f32, focused: bool) -> Rect {
    if focused {
        grid.shrink2(vec2(14., if grid.height() < 640. { 9. } else { 18. }))
    } else {
        grid.shrink(if gap < 15. { 13. } else { 18. })
    }
}

pub(super) fn board(ui: &Ui, bar: Rect, cards: &[Card]) {
    let center = bar.center_top() + vec2(0., 16.);
    for (i, &c) in cards.iter().enumerate() {
        let x = (i as f32 - (cards.len() - 1) as f32 / 2.) * 34.;
        card(
            ui,
            Rect::from_center_size(center + vec2(x, 0.), vec2(29., 39.)),
            c,
        );
    }
}
