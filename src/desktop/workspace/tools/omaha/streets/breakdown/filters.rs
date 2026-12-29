use super::*;
use wsolver::equity::omaha::postflop::navigation::breakdown::Row;

#[derive(Default)]
pub(super) struct Filters {
    kept: Vec<(Kind, &'static str)>,
}

impl Filters {
    pub(super) fn accepts(&self, row: &Row) -> bool {
        self.kept.iter().all(|(kind, _)| kind.matches(row))
    }

    pub(super) fn active(&self) -> bool {
        !self.kept.is_empty()
    }
}

impl Mix {
    fn changed(&mut self, ui: &Ui) {
        self.chosen = None;
        self.hand = None;
        ui.ctx().request_discard("Update the viewed Omaha hands");
    }

    pub(super) fn scope(&mut self, ui: &Ui, r: Rect) -> Rect {
        if !self.filters.active() {
            return r;
        }
        let line = r.with_max_y(r.top() + 34.);
        ui.painter().rect_filled(line, 8, rgb(23, 57, 61));
        let description = self
            .filters
            .kept
            .iter()
            .map(|v| v.1)
            .collect::<Vec<_>>()
            .join("  +  ");
        let names = format!("Kept   ·   {description}");
        let area = line.with_max_x(line.right() - 197.);
        let size = ui
            .painter()
            .layout_no_wrap(names.clone(), bold(14.), MINT)
            .size()
            .x;
        heading(
            ui,
            area.left_center() + vec2(11., 0.),
            &names,
            14. * ((area.width() - 17.) / size).min(1.),
            MINT,
        );
        readout(ui, area, "filter summary", || {
            format!(
                "Active range filters. {description}. Range and move shares use the full decision."
            )
        });
        let undo = button(
            ui,
            rect(line.right() - 190., line.top(), 66., 34.),
            "Undo",
            None,
        ) || shortcut(ui, Key::Backspace);
        let reset = button(
            ui,
            rect(line.right() - 117., line.top(), 117., 34.),
            "Clear filters",
            None,
        );
        if reset || undo {
            if reset {
                self.filters.kept.clear();
            } else {
                self.filters.kept.pop();
            }
            self.changed(ui);
        }
        r.with_min_y(line.bottom() + 10.)
    }

    pub(super) fn keep(
        &mut self,
        ui: &Ui,
        r: Rect,
        kind: Option<Kind>,
        name: &'static str,
        narrows: bool,
    ) -> Rect {
        let Some(key) = kind.filter(|_| narrows) else {
            return r;
        };
        let (left, right) = r.split_left_right_at_fraction(0.50);
        let keep = button_response(ui, left.with_max_x(left.right() - 4.), "Keep group", None);
        keep.widget_info(|| WidgetInfo::labeled(Role::Button, keep.enabled(), "Keep group"));
        if keep.clicked() || shortcut(ui, Key::K) {
            self.filters.kept.push((key, name));
            self.changed(ui);
        }
        keep.on_hover_text("K · Keep just these hands, then look at another group.");
        right.with_min_x(right.left() + 4.)
    }
}
