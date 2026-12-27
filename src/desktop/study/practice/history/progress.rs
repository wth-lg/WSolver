use super::*;

pub(super) struct Progress {
    pub(super) active: bool,
    size: usize,
    selected: usize, // Zero is always the newest group.
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            active: false,
            size: 5,
            selected: 0,
        }
    }
}

struct Group {
    count: usize,
    graded: usize,
    mean: Option<f64>,
}

impl Group {
    fn new(rows: &[(usize, &Answer)]) -> Self {
        let mut graded = 0;
        let mut total = 0.;
        for loss in rows.iter().filter_map(|(_, a)| a.grade.loss()) {
            graded += 1;
            total += f64::from(loss);
        }
        Self {
            count: rows.len(),
            graded,
            mean: (graded > 0).then(|| total / graded as f64),
        }
    }

    fn sample(&self) -> String {
        format!("{} of {} graded", self.graded, self.count)
    }

    fn detail(&self, ui: &Ui, r: Rect, previous: Option<&Self>, size: usize) {
        ui.painter().rect_filled(r, 10, WELL);
        let p = r.min + vec2(16., 22.);
        label(ui, p, "Average EV loss per graded answer", 15., TEXT);
        let score = self
            .mean
            .map_or_else(|| "Ungraded".into(), |v| format!("{} bb", bb(v)));
        ui.painter().text(
            p + vec2(0., 36.),
            Align2::LEFT_CENTER,
            &score,
            fit(ui, &score, 29., r.width() - 32.),
            MINT,
        );
        label(ui, p + vec2(0., 66.), self.sample(), 14., MUTED);
        ui.painter()
            .hline(r.shrink(16.).x_range(), p.y + 86., Stroke::new(1., LINE));
        let pos = pos2(p.x, r.bottom() - 67.);
        let Some(old) = previous else {
            heading(ui, pos, "No previous group", 16., TEXT);
            label(
                ui,
                pos + vec2(0., 26.),
                "This is the oldest matching group.",
                14.,
                MUTED,
            );
            return;
        };
        let (change, color) = match self.mean.zip(old.mean) {
            None => ("No comparison".into(), TEXT),
            Some((a, b)) if a == b => ("No change".into(), TEXT),
            Some((a, b)) if a < b => (format!("{} bb lower", bb(b - a)), MINT),
            Some((a, b)) => (format!("{} bb higher", bb(a - b)), GOLD),
        };
        heading(ui, pos, change, 18., color);
        let value = old
            .mean
            .map_or_else(|| "—".into(), |v| format!("{} bb", bb(v)));
        let line = format!("Previous   {value}   ·   {}", old.sample());
        ui.painter().text(
            pos + vec2(0., 25.),
            Align2::LEFT_CENTER,
            &line,
            fit(ui, &line, 14., r.width() - 28.),
            TEXT,
        );
        let note = if self.graded == 0 || old.graded == 0 {
            "A group has no graded answers."
        } else if self.graded < size || old.graded < size {
            "Partial comparison · short sample"
        } else {
            "Both groups are fully graded"
        };
        label(ui, pos + vec2(0., 47.), note, 14., MUTED);
    }
}

impl Progress {
    pub(super) fn latest(&mut self) {
        self.selected = 0;
    }

    pub(super) fn tabs(&mut self, ui: &Ui, r: Rect) -> bool {
        let old = self.active;
        for (i, title) in ["Answers", "Progress"].into_iter().enumerate() {
            let area = rect(r.left() + 196. + i as f32 * 98., r.top(), 95., 34.);
            if select(ui, area, title, self.active == (i == 1)) {
                self.active = i == 1;
            }
        }
        self.active != old
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        rows: &[(usize, &Answer)],
        reset: &mut bool,
    ) -> (std::ops::Range<usize>, f32) {
        let y = r.top() + 68.;
        let old = (self.size, self.selected);
        right(ui, pos2(r.right() - 156., y + 17.), "Group size", 14., TEXT);
        for (i, n) in [5, 10, 20].into_iter().enumerate() {
            let area = rect(r.right() - 144. + i as f32 * 50., y, 44., 34.);
            if select(ui, area, &n.to_string(), self.size == n) && self.size != n {
                self.size = n;
                self.latest();
            }
        }
        let groups: Vec<_> = rows.chunks(self.size).map(Group::new).collect();
        let section = r.with_min_y(r.top() + 116.);
        if groups.is_empty() {
            self.latest();
            heading(
                ui,
                section.min + vec2(12., 24.),
                "Average EV loss per graded answer",
                18.,
                TEXT,
            );
            label(
                ui,
                section.min + vec2(12., 52.),
                "Progress uses matching answers in saved order, grouped from the newest.",
                15.,
                MUTED,
            );
            return (0..0, section.top() + 89.);
        }
        let h = if r.height() < 640. { 196. } else { 218. };
        let plot = rect(r.left() + 318., section.top(), r.width() - 318., h);
        self.chart(ui, plot, &groups);
        *reset |= old != (self.size, self.selected);
        let current = &groups[self.selected];
        current.detail(
            ui,
            rect(r.left(), section.top(), 306., h),
            groups.get(self.selected + 1),
            self.size,
        );
        let y = plot.bottom() + 20.;
        let name = if self.selected == 0 {
            "Latest group"
        } else {
            "Selected group"
        };
        heading(
            ui,
            pos2(r.left(), y),
            format!(
                "{name}  ·  {} of {}",
                groups.len() - self.selected,
                groups.len()
            ),
            16.,
            TEXT,
        );
        right(
            ui,
            pos2(r.right(), y),
            "Groups start with the newest matches. Use the left and right arrow keys to browse.",
            14.,
            MUTED,
        );
        let start = self.selected * self.size;
        (start..start + current.count, y + 13.)
    }

    fn chart(&mut self, ui: &Ui, r: Rect, groups: &[Group]) {
        let count = groups.len();
        self.selected = self.selected.min(count - 1);
        ui.painter().rect_filled(r, 10, WELL);
        heading(
            ui,
            r.min + vec2(16., 24.),
            "Average loss · big blinds (bb)",
            16.,
            TEXT,
        );
        label(ui, r.min + vec2(254., 24.), "Lower is better", 14., MUTED);
        let key = if ui.is_enabled() { shortcut(ui) } else { None };
        for (i, (title, delta, arrow)) in
            [("Older", 1, Key::ArrowLeft), ("Newer", -1, Key::ArrowRight)]
                .into_iter()
                .enumerate()
        {
            let area = rect(r.right() - 174. + i as f32 * 83., r.top() + 9., 76., 30.);
            if let Some(next) = self
                .selected
                .checked_add_signed(delta)
                .filter(|&n| n < count)
            {
                if button(ui, area, title, None) || key == Some(arrow) {
                    self.selected = next;
                }
            } else {
                ui.painter().text(
                    area.center(),
                    Align2::CENTER_CENTER,
                    title,
                    bold(14.),
                    MUTED,
                );
            }
        }

        const WINDOW: usize = 7;
        let newest = self.selected / WINDOW * WINDOW;
        let end = (newest + WINDOW).min(count);
        let peak = groups.iter().filter_map(|g| g.mean).fold(0., f64::max);
        let w = (r.width() - 20.) / (end - newest) as f32;
        let baseline = r.bottom() - 52.;
        for j in 0..=2 {
            let y = baseline - j as f32 * (r.height() - 130.) / 2.;
            ui.painter()
                .hline(r.shrink(14.).x_range(), y, Stroke::new(1., LINE));
        }
        for (i, k) in (newest..end).rev().enumerate() {
            let group = &groups[k];
            let area = rect(
                r.left() + 12. + i as f32 * w,
                r.top() + 48.,
                w - 4.,
                r.height() - 56.,
            );
            let hit = hit(ui, area, ("progress group", k));
            if hit.clicked() {
                self.selected = k;
            }
            let selected = self.selected == k;
            let value = group.mean.map_or_else(|| "—".into(), bb);
            let title = if k == 0 {
                "Latest".to_owned()
            } else {
                format!("Group {}", count - k)
            };
            hit.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    ui.is_enabled(),
                    selected,
                    format!("{title}, {value} bb, {}", group.sample()),
                )
            });
            highlight(ui, area, &hit, selected);
            let x = area.center().x;
            let top = match group.mean {
                Some(v) if v > 0. => {
                    let height = ((v / peak) as f32 * (r.height() - 130.)).max(1.);
                    let width = (area.width() * 0.48).min(54.);
                    ui.painter().rect_filled(
                        rect(x - width / 2., baseline - height, width, height),
                        4,
                        if selected { MINT } else { BLUE },
                    );
                    baseline - height
                }
                Some(_) => {
                    ui.painter().circle_filled(
                        pos2(x, baseline),
                        3.,
                        if selected { MINT } else { BLUE },
                    );
                    baseline
                }
                None => baseline,
            };
            let center = |y, text: &str, font, color| {
                ui.painter()
                    .text(pos2(x, y), Align2::CENTER_CENTER, text, font, color)
            };
            let sample = format!("{}/{} graded", group.graded, group.count);
            center(
                top - 14.,
                &value,
                fit(ui, &value, 14., area.width() - 8.),
                TEXT,
            );
            center(
                baseline + 15.,
                &title,
                bold(13.),
                if selected { MINT } else { TEXT },
            );
            center(baseline + 33., &sample, FontId::proportional(12.), MUTED);
        }
    }
}

fn select(ui: &Ui, r: Rect, name: &str, selected: bool) -> bool {
    let response = hit(ui, r, ("progress", name));
    response
        .widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, name));
    ui.painter().rect_filled(r, 7, WELL);
    highlight(ui, r, &response, selected);
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        name,
        bold(14.),
        if selected { MINT } else { TEXT },
    );
    response.clicked()
}

fn highlight(ui: &Ui, r: Rect, response: &Response, selected: bool) {
    if selected {
        ui.painter().rect_filled(r, 7, rgb(26, 55, 60));
    }
    if response.has_focus() {
        outline(ui, r, 7, TEXT);
    } else if selected {
        outline(ui, r, 7, MINT);
    } else if response.hovered() {
        outline(ui, r, 7, MUTED);
    }
}
