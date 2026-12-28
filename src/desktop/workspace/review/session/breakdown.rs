//! A view over the current report. Request indices stay tied to their original grades.
use super::{panel::loss, *};
use chop_solver::tree::Kind;
use history::review::Position;

#[derive(Default, Clone, Copy)]
pub(super) enum View {
    #[default]
    All,
    Groups(Split, Metric),
    Detail(Bucket, Metric),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Split {
    Both,
    Street,
    Action,
    Situation,
    Position,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Metric {
    Total,
    Mean,
    Largest,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Bucket {
    Both(Street, Kind),
    Street(Street),
    Action(Kind),
    Facing(bool),
    Position(Position),
}

impl Bucket {
    fn title(self) -> String {
        match self {
            Self::Both(s, a) => format!("{s:?} {a:?}"),
            Self::Street(s) => format!("{s:?}"),
            Self::Action(a) => format!("{a:?}"),
            Self::Facing(true) => "Facing a bet or raise".into(),
            Self::Facing(false) => "Free to check".into(),
            Self::Position(Position::Oop) => "Out of position (OOP)".into(),
            Self::Position(Position::Ip) => "In position (IP)".into(),
        }
    }

    fn split(self) -> Split {
        match self {
            Self::Both(..) => Split::Both,
            Self::Street(_) => Split::Street,
            Self::Action(_) => Split::Action,
            Self::Facing(_) => Split::Situation,
            Self::Position(_) => Split::Position,
        }
    }
}

impl View {
    pub(super) fn back(&mut self) -> bool {
        *self = match *self {
            Self::All => return false,
            Self::Groups(..) => Self::All,
            Self::Detail(key, order) => Self::Groups(key.split(), order),
        };
        true
    }
}

struct Group {
    key: Bucket,
    items: Vec<usize>,
    total: f64,
    largest: f64,
}

impl Group {
    fn value(&self, metric: Metric) -> f64 {
        match metric {
            Metric::Total => self.total,
            Metric::Mean => self.total / self.items.len() as f64,
            Metric::Largest => self.largest,
        }
    }
}

fn groups(report: &Report, records: &[Record], by: Split, order: Metric) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for ranked in &report.ranked {
        let i = ranked.request_index;
        let row = &report.rows[i];
        let review = records[row.hand_index]
            .review
            .as_ref()
            .expect("graded hand");
        let d = &review.decisions[row.decision_index];
        let key = match by {
            Split::Both => Bucket::Both(d.street, d.observed.kind),
            Split::Street => Bucket::Street(d.street),
            Split::Action => Bucket::Action(d.observed.kind),
            Split::Situation => Bucket::Facing(d.observed.to_call_bb > 0.),
            Split::Position => Bucket::Position(d.hero),
        };
        if let Some(group) = groups.iter_mut().find(|g| g.key == key) {
            group.items.push(i);
            group.total += ranked.ev_loss_bb;
        } else {
            groups.push(Group {
                key,
                items: vec![i],
                total: ranked.ev_loss_bb,
                // Ranked grades arrive in descending loss, then request order.
                largest: ranked.ev_loss_bb,
            });
        }
    }
    // Stable ties keep the first ranked member after preferring more grades.
    groups.sort_by(|a, b| {
        b.value(order)
            .total_cmp(&a.value(order))
            .then(b.items.len().cmp(&a.items.len()))
    });
    groups
}

pub(super) fn summary(ui: &Ui, r: Rect, report: &Report) -> View {
    if button(ui, r.with_max_x(r.left() + 136.), "Breakdown", Some(BLUE)) {
        return View::Groups(Split::Both, Metric::Total);
    }
    let Some(top) = report.groups.iter().rev().max_by(|a, b| {
        a.ev_loss_bb
            .total_cmp(&b.ev_loss_bb)
            .then(a.graded.cmp(&b.graded))
    }) else {
        return View::All;
    };
    let bucket = Bucket::Both(top.street, top.action);
    let caption = if top.ev_loss_bb > 0. {
        "Most EV loss"
    } else {
        "View group"
    };
    let name = format!(
        "{caption}   ·   {} ×{}   ·   {}",
        bucket.title(),
        top.graded,
        loss(top.ev_loss_bb)
    );
    if button(
        ui,
        rect(r.left() + 146., r.top(), 360., r.height()),
        &name,
        None,
    ) {
        return View::Detail(bucket, Metric::Total);
    }
    if let Some(most) = report.groups.iter().max_by_key(|g| g.graded)
        && most.graded > top.graded
    {
        let key = Bucket::Both(most.street, most.action);
        let text = format!("Most graded   ·   {} ×{}", key.title(), most.graded);
        if button(ui, r.with_min_x(r.left() + 516.), &text, None) {
            return View::Detail(key, Metric::Total);
        }
    } else {
        let n = report.groups.len();
        let unit = if n == 1 { "group" } else { "groups" };
        let skipped = report.counts.requested - report.counts.graded;
        right(
            ui,
            r.right_center(),
            format!("{n} {unit}   ·   {skipped} skipped"),
            14.,
            MUTED,
        );
    }
    View::All
}

impl Queue {
    pub(super) fn breakdown(&mut self, ui: &mut Ui, r: Rect, records: &[Record]) -> Option<usize> {
        let p = r.min;
        if matches!(self.view, View::Groups(..))
            && self.pattern_button(ui, rect(p.x + 485., p.y, 162., 34.), records)
        {
            return None;
        }
        let report = self.report.as_ref()?;
        if button(
            ui,
            rect(r.right() - 143., p.y, 143., 34.),
            "All decisions",
            None,
        ) {
            self.view = View::All;
            return None;
        }
        let View::Detail(key, order) = self.view else {
            if let View::Groups(by, order) = self.view {
                self.view = overview(ui, r, report, records, by, order);
                if matches!(self.view, View::Detail(..)) {
                    self.scroll_to = Some(0);
                }
            }
            return None;
        };
        let Some(group) = groups(report, records, key.split(), order)
            .into_iter()
            .find(|g| g.key == key)
        else {
            self.view = View::All;
            return None;
        };
        heading(ui, p + vec2(0., 17.), key.title(), 23., TEXT);
        if button(
            ui,
            rect(p.x + 352., p.y, 144., 34.),
            "Retry group",
            Some(MINT),
        ) {
            self.retry = retry::Drill::new(report, Some(&group.items));
            return None;
        }
        if button(ui, rect(p.x + 506., p.y, 141., 34.), "Breakdown", None) {
            self.view.back();
            return None;
        }
        let count = group.items.len();
        let graded = report.counts.graded;
        heading(
            ui,
            p + vec2(0., 63.),
            format!("{count} of {graded} grades"),
            17.,
            MINT,
        );
        label(
            ui,
            p + vec2(204., 63.),
            format!(
                "EV loss   {}     ·     Mean   {}     ·     Highest loss first",
                loss(group.total),
                loss(group.value(Metric::Mean))
            ),
            15.,
            TEXT,
        );
        label(
            ui,
            r.left_bottom() - vec2(0., 16.),
            "Inspect opens the recorded choice with its saved ranges. Retry group hides the answers.",
            14.,
            MUTED,
        );
        let list = r.with_min_y(p.y + 94.).with_max_y(r.bottom() - 39.);
        self.rows(ui, list, records, Some(&group.items)).0
    }
}

fn overview(
    ui: &mut Ui,
    r: Rect,
    report: &Report,
    records: &[Record],
    by: Split,
    order: Metric,
) -> View {
    let p = r.min;
    let total = report.total_ev_loss_bb.unwrap_or_default();
    heading(ui, p + vec2(0., 17.), "Session breakdown", 23., TEXT);
    let counts = &report.counts;
    label(
        ui,
        p + vec2(229., 18.),
        format!(
            "{} graded · {} skipped · {}",
            counts.graded,
            counts.requested - counts.graded,
            loss(total)
        ),
        14.,
        MINT,
    );
    label(ui, p + vec2(0., 69.), "Group by", 15., MUTED);
    for (i, (split, name)) in [
        (Split::Both, "Street + action"),
        (Split::Street, "Street"),
        (Split::Action, "Recorded action"),
        (Split::Situation, "Situation"),
        (Split::Position, "Position"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = rect(p.x + 88. + i as f32 * 144., p.y + 52., 136., 34.);
        if button(ui, b, name, (by == split).then_some(BLUE)) && by != split {
            return View::Groups(split, order);
        }
    }
    label(ui, p + vec2(10., 116.), "Group", 14., MUTED);
    right(ui, p + vec2(231., 116.), "Graded", 14., MUTED);
    label(ui, p + vec2(244., 116.), "Rank by", 14., MUTED);
    let columns = [
        (Metric::Total, "Total loss", 305., 395.),
        (Metric::Mean, "Mean per grade", 403., 521.),
        (Metric::Largest, "Largest loss", 529., 694.),
    ];
    for (metric, name, left, end) in columns {
        if button(
            ui,
            rect(p.x + left, p.y + 99., end - left, 34.),
            name,
            (order == metric).then_some(MINT),
        ) && order != metric
        {
            return View::Groups(by, metric);
        }
    }
    let groups = groups(report, records, by, order);
    let peak = groups.first().map_or(0., |g| g.value(order));
    let list = rect(p.x, p.y + 144., 800., 326.);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(list));
    inner.shrink_clip_rect(list);
    let mut view = View::Groups(by, order);
    ScrollArea::vertical()
        .id_salt(("breakdown", by as usize, order as usize))
        .show(&mut inner, |ui| {
            for (i, g) in groups.into_iter().enumerate() {
                let (_, tile) = ui.allocate_space(vec2(790., 60.));
                if !ui.is_rect_visible(tile) {
                    continue;
                }
                let ui = &ui.new_child(UiBuilder::new().id_salt(i).max_rect(tile));
                ui.painter().rect_filled(tile, 8, WELL);
                let at = |x| tile.min + vec2(x, 24.);
                heading(ui, at(10.), g.key.title(), 16., TEXT);
                right(ui, at(231.), g.items.len(), 15., TEXT);
                for (metric, _, _, end) in columns {
                    let color = if order == metric { MINT } else { TEXT };
                    let amount = loss(g.value(metric));
                    let pos = at(end - 10.);
                    if metric == Metric::Largest {
                        right(
                            ui,
                            pos,
                            format!("Item {} · {amount}", g.items[0] + 1),
                            14.,
                            color,
                        );
                    } else {
                        right(ui, pos, amount, 15., color);
                    }
                }
                let bar = rect(tile.left() + 10., tile.top() + 45., 674., 5.);
                ui.painter().rect_filled(bar, 3, LINE);
                let value = g.value(order);
                if peak > 0. && value > 0. {
                    ui.painter().rect_filled(
                        bar.with_max_x(bar.left() + bar.width() * (value / peak) as f32),
                        3,
                        MINT,
                    );
                }
                if button(
                    ui,
                    rect(tile.left() + 702., tile.top() + 13., 78., 34.),
                    "View",
                    None,
                ) {
                    view = View::Detail(g.key, order);
                }
            }
        });
    let bars = match order {
        _ if peak == 0. => "All graded decisions have zero modeled EV loss.",
        Metric::Total => "A full bar marks the highest total loss.",
        Metric::Mean => "A full bar marks the highest mean loss per graded decision.",
        Metric::Largest => "A full bar marks the largest loss on one decision.",
    };
    label(
        ui,
        p + vec2(0., 495.),
        format!("{bars} Ranking uses unrounded values."),
        14.,
        TEXT,
    );
    label(
        ui,
        p + vec2(0., 523.),
        "Modeled EV loss in big blinds (bb) includes zero-loss grades. Small or selective samples can mislead.",
        14.,
        MUTED,
    );
    view
}
