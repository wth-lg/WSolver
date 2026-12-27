use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, PartialEq)]
enum By {
    #[default]
    Action,
    Street,
    Position,
}

impl By {
    fn key(self, answer: &Answer) -> &str {
        match self {
            // Separate exact sizes even when the row rounds them to the same label.
            Self::Action => &answer.choice,
            Self::Street => answer.street(),
            Self::Position => answer.position(),
        }
    }
}

#[derive(Default)]
pub(super) struct Costs {
    by: By,
    selected: usize,
}

impl Costs {
    pub(super) fn first(&mut self) {
        self.selected = 0;
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        rows: &mut Vec<(usize, &Answer)>,
        reset: &mut bool,
    ) -> f32 {
        let y = r.top() + 115.;
        label(ui, pos2(r.left(), y + 17.), "Group by", 14., TEXT);
        let modes = [
            (By::Action, "Action"),
            (By::Street, "Street"),
            (By::Position, "Position"),
        ];
        for (i, (by, title)) in modes.into_iter().enumerate() {
            let area = rect(r.left() + 75. + i as f32 * 96., y, 90., 34.);
            if select(ui, area, title, self.by == by) && self.by != by {
                self.by = by;
                self.first();
                *reset = true;
            }
        }
        if rows.is_empty() {
            return y + 55.;
        }
        let mut groups = BTreeMap::<_, Stats>::new();
        let mut all = Stats::default();
        for &(_, a) in rows.iter() {
            groups.entry(self.by.key(a)).or_default().add(a.grade);
            all.add(a.grade);
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        // Missing costs follow real zeroes. Ties keep their order across row sorts.
        groups.sort_by(|(_, a), (_, b)| {
            (a.graded == 0)
                .cmp(&(b.graded == 0))
                .then_with(|| b.total.total_cmp(&a.total))
        });
        let summary = if all.graded == 0 {
            "No graded answers · Missed targets have no cost estimate".to_owned()
        } else {
            format!(
                "{} graded   ·   {} ungraded   ·   {} total EV loss",
                all.graded,
                all.count - all.graded,
                all.sum()
            )
        };
        right(ui, pos2(r.right(), y + 17.), summary, 15., TEXT);

        let old = self.selected;
        let nav = self.table(ui, r.with_min_y(y), &groups);
        let count = groups.len();
        let key = groups[self.selected].0;
        *reset |= self.selected != old;
        rows.retain(|(_, a)| self.by.key(a) == key);
        heading(
            ui,
            nav.left_center(),
            format!("Review   ·   {key}"),
            16.,
            TEXT,
        );
        let hint = if count > 1 {
            format!(
                "Group {} of {count}  ·  Left/right groups  ·  PgUp/PgDn hands",
                self.selected + 1
            )
        } else if rows.len() > 2 {
            "PgUp / PgDn to scroll answers".to_owned()
        } else {
            String::new()
        };
        label(ui, nav.left_center() + vec2(292., 0.), hint, 14., MUTED);
        nav.bottom() + 7.
    }

    fn table(&mut self, ui: &Ui, r: Rect, groups: &[(&str, Stats)]) -> Rect {
        let y = r.top();
        let per_page = if r.height() < 525. { 4 } else { 6 };
        let count = groups.len();
        let nav = rect(
            r.left(),
            y + 72. + per_page.min(count) as f32 * 36.,
            r.width(),
            30.,
        );
        self.navigate(ui, nav, count, per_page);
        let start = self.selected / per_page * per_page;
        let name = match self.by {
            By::Action => "Chosen action · bb",
            By::Street => "Street",
            By::Position => "Position",
        };
        let x = r.left() + 14.;
        let total = r.right() - 337.;
        let graded = r.right() - 184.;
        let avg = r.right() - 14.;
        label(ui, pos2(x, y + 54.), name, 14., MUTED);
        for (end, title) in [
            (total, "Total EV loss"),
            (graded, "Graded"),
            (avg, "Per graded answer"),
        ] {
            right(ui, pos2(end, y + 54.), title, 14., MUTED);
        }
        let peak = groups[0].1.total;
        for (i, (key, stats)) in groups.iter().enumerate().skip(start).take(per_page) {
            let area = rect(r.left(), y + 70. + (i - start) as f32 * 36., r.width(), 32.);
            let hit = hit(ui, area, ("cost group", key));
            if hit.clicked() {
                self.selected = i;
            }
            let selected = self.selected == i;
            let sum = stats.sum();
            let sample = format!("{} of {}", stats.graded, stats.count);
            let mean = stats.avg();
            hit.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    ui.is_enabled(),
                    selected,
                    format!("{key}, {sum} loss, {sample} graded, {mean} per graded answer"),
                )
            });
            ui.painter().rect_filled(area, 7, WELL);
            highlight(ui, area, &hit, selected);
            let cy = area.center().y;
            let color = if selected { MINT } else { TEXT };
            heading(ui, pos2(x, cy), key, 15., color);
            if stats.total > 0. {
                let left = x + 220.;
                let width = (total - 152. - left) * (stats.total / peak) as f32;
                ui.painter().rect_filled(
                    rect(left, cy - 4., width.max(1.), 8.),
                    4,
                    if selected { MINT } else { BLUE },
                );
            }
            right(ui, pos2(total, cy), sum, 15., color);
            right(ui, pos2(graded, cy), sample, 14., TEXT);
            right(ui, pos2(avg, cy), mean, 15., TEXT);
        }
        nav
    }

    fn navigate(&mut self, ui: &Ui, nav: Rect, count: usize, size: usize) {
        if ui.is_enabled() {
            match shortcut(ui) {
                Some(Key::ArrowLeft) => self.selected = self.selected.saturating_sub(1),
                Some(Key::ArrowRight) => self.selected += 1,
                Some(Key::Home) => self.first(),
                Some(Key::End) => self.selected = count - 1,
                _ => {}
            }
        }
        self.selected = self.selected.min(count - 1);
        let page = self.selected / size;
        if page > 0
            && button(
                ui,
                nav.with_min_x(nav.right() - 224.)
                    .with_max_x(nav.right() - 112.),
                "Previous page",
                None,
            )
        {
            self.selected = (page - 1) * size;
        }
        if (page + 1) * size < count
            && button(ui, nav.with_min_x(nav.right() - 104.), "Next page", None)
        {
            self.selected = (page + 1) * size;
        }
    }
}
