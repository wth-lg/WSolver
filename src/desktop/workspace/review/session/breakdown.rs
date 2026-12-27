//! A view over the current report. Request indices stay tied to their original grades.
use super::{panel::loss, *};
use chop_solver::tree::Kind;
use history::batch::Status;

#[derive(Default, Clone, Copy)]
pub(super) enum View {
    #[default]
    All,
    Groups(Split),
    Detail(Bucket),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Split {
    Both,
    Street,
    Action,
    Situation,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Bucket {
    Both(Street, Kind),
    Street(Street),
    Action(Kind),
    Facing(bool),
}

impl Bucket {
    fn title(self) -> String {
        match self {
            Self::Both(s, a) => format!("{s:?} {a:?}"),
            Self::Street(s) => format!("{s:?}"),
            Self::Action(a) => format!("{a:?}"),
            Self::Facing(true) => "Facing a bet or raise".into(),
            Self::Facing(false) => "Free to check".into(),
        }
    }

    fn split(self) -> Split {
        match self {
            Self::Both(..) => Split::Both,
            Self::Street(_) => Split::Street,
            Self::Action(_) => Split::Action,
            Self::Facing(_) => Split::Situation,
        }
    }
}

impl View {
    pub(super) fn back(&mut self) -> bool {
        *self = match *self {
            Self::All => return false,
            Self::Groups(_) => Self::All,
            Self::Detail(key) => Self::Groups(key.split()),
        };
        true
    }
}

struct Group {
    key: Bucket,
    items: Vec<usize>,
    total: f64,
}

impl Group {
    fn mean(&self) -> String {
        loss(self.total / self.items.len() as f64)
    }
}

fn groups(report: &Report, by: Split) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for ranked in &report.ranked {
        let i = ranked.request_index;
        let row = &report.rows[i];
        let (Some(s), Some(a), Status::Graded { ev_loss_bb, .. }) =
            (row.street, &row.observed, &row.status)
        else {
            continue;
        };
        let key = match by {
            Split::Both => Bucket::Both(s, a.kind),
            Split::Street => Bucket::Street(s),
            Split::Action => Bucket::Action(a.kind),
            Split::Situation => Bucket::Facing(a.to_call_bb > 0.),
        };
        if let Some(group) = groups.iter_mut().find(|g| g.key == key) {
            group.items.push(i);
            group.total += ev_loss_bb;
        } else {
            groups.push(Group {
                key,
                items: vec![i],
                total: *ev_loss_bb,
            });
        }
    }
    groups.sort_by(|a, b| {
        b.total
            .total_cmp(&a.total)
            .then(b.items.len().cmp(&a.items.len()))
    });
    groups
}

pub(super) fn summary(ui: &Ui, r: Rect, report: &Report) -> View {
    if button(ui, r.with_max_x(r.left() + 136.), "Breakdown", Some(BLUE)) {
        return View::Groups(Split::Both);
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
        return View::Detail(bucket);
    }
    if let Some(most) = report.groups.iter().max_by_key(|g| g.graded)
        && most.graded > top.graded
    {
        let key = Bucket::Both(most.street, most.action);
        let text = format!("Most frequent   ·   {} ×{}", key.title(), most.graded);
        if button(ui, r.with_min_x(r.left() + 516.), &text, None) {
            return View::Detail(key);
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
        let report = self.report.as_ref()?;
        let p = r.min;
        if button(
            ui,
            rect(r.right() - 143., p.y, 143., 34.),
            "All decisions",
            None,
        ) {
            self.view = View::All;
            return None;
        }
        let View::Detail(key) = self.view else {
            if let View::Groups(by) = self.view {
                self.view = overview(ui, r, report, by);
                if matches!(self.view, View::Detail(_)) {
                    self.scroll_to = Some(0);
                }
            }
            return None;
        };
        let Some(group) = groups(report, key.split())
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
                group.mean()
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

fn overview(ui: &mut Ui, r: Rect, report: &Report, by: Split) -> View {
    let p = r.min;
    let total = report.total_ev_loss_bb.unwrap_or_default();
    heading(ui, p + vec2(0., 17.), "Session breakdown", 23., TEXT);
    let counts = &report.counts;
    label(
        ui,
        p + vec2(250., 18.),
        format!(
            "{} of {} graded    ·    {} EV loss",
            counts.graded,
            counts.requested,
            loss(total)
        ),
        15.,
        MINT,
    );
    label(ui, p + vec2(0., 69.), "Group by", 15., MUTED);
    for (i, (split, name)) in [
        (Split::Both, "Street + action"),
        (Split::Street, "Street"),
        (Split::Action, "Recorded action"),
        (Split::Situation, "Situation"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = rect(p.x + 88. + i as f32 * 180., p.y + 52., 172., 34.);
        if button(ui, b, name, (by == split).then_some(BLUE)) && by != split {
            return View::Groups(split);
        }
    }
    label(ui, p + vec2(10., 114.), "Group", 14., MUTED);
    for (x, name) in [
        (246., "Graded"),
        (382., "Total loss"),
        (506., "Mean loss"),
        (684., "Largest loss"),
    ] {
        right(ui, p + vec2(x, 114.), name, 14., MUTED);
    }
    let list = rect(p.x, p.y + 132., 800., 338.);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(list));
    inner.shrink_clip_rect(list);
    let mut view = View::Groups(by);
    ScrollArea::vertical()
        .id_salt(("breakdown", by as usize))
        .show(&mut inner, |ui| {
            for (i, g) in groups(report, by).into_iter().enumerate() {
                let (_, tile) = ui.allocate_space(vec2(790., 60.));
                if !ui.is_rect_visible(tile) {
                    continue;
                }
                let ui = &ui.new_child(UiBuilder::new().id_salt(i).max_rect(tile));
                ui.painter().rect_filled(tile, 8, WELL);
                let at = |x| tile.min + vec2(x, 24.);
                heading(ui, at(10.), g.key.title(), 16., TEXT);
                right(ui, at(246.), g.items.len(), 15., TEXT);
                right(ui, at(382.), loss(g.total), 16., MINT);
                right(ui, at(506.), g.mean(), 15., TEXT);
                let first = g.items[0];
                if let Status::Graded { ev_loss_bb, .. } = report.rows[first].status {
                    right(
                        ui,
                        at(684.),
                        format!("Item {}  ·  {}", first + 1, loss(ev_loss_bb)),
                        14.,
                        TEXT,
                    );
                }
                let bar = rect(tile.left() + 10., tile.top() + 45., 674., 5.);
                ui.painter().rect_filled(bar, 3, LINE);
                if total > 0. && g.total > 0. {
                    ui.painter().rect_filled(
                        bar.with_max_x(bar.left() + bar.width() * (g.total / total) as f32),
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
                    view = View::Detail(g.key);
                }
            }
        });
    label(
        ui,
        p + vec2(0., 495.),
        "Bars show each group’s share of total EV loss. Values round to 0.001 bb. Ranking uses full precision.",
        14.,
        TEXT,
    );
    label(
        ui,
        p + vec2(0., 523.),
        "Only these grades count, including zero loss. A small sample can’t establish a habit. Cash results stay separate.",
        14.,
        MUTED,
    );
    view
}
