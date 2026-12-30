//! Page indices are presentation only. Each row points back to the frozen replay.
mod loss;

use super::*;
use history::{
    analysis::WagerIssue,
    batch::patterns::{
        Group, GroupBy, Loss, Missing, Pattern, Patterns, RESPONSES, Rank, position,
    },
};

const PAGE: usize = 5;

pub(super) struct Page {
    scope: Id,
    revision: Option<usize>,
    record_count: usize,
    description: String,
    data: Patterns,
    group_by: GroupBy,
    loss: Loss,
    choosing_loss: bool,
    rank: Rank,
    order: Vec<usize>,
    start: usize,
    detail: Option<usize>,
    member: usize,
}

impl Queue {
    pub(super) fn start_board_report(
        &mut self,
        ui: &Ui,
        records: &[Record],
        filter: &filter::Filter,
    ) {
        self.patterns = None;
        self.show_patterns(
            ui,
            records,
            filter.active().then_some(filter),
            GroupBy::Board,
        );
        self.focus = None;
    }

    pub(super) fn pattern_button(&mut self, ui: &Ui, r: Rect, records: &[Record]) -> bool {
        if !button(ui, r, "Decision patterns", Some(BLUE)) || repeating(ui) {
            return false;
        }
        self.show_patterns(ui, records, None, GroupBy::Line);
        self.focus = Some(ui.make_persistent_id("Current filter"));
        true
    }

    fn show_patterns(
        &mut self,
        ui: &Ui,
        records: &[Record],
        filter: Option<&filter::Filter>,
        group_by: GroupBy,
    ) {
        let rank = self
            .patterns
            .as_ref()
            .map_or(Rank::Frequency, |page| page.rank);
        let loss = self.patterns.as_ref().map_or(Loss::All, |page| page.loss);
        let report = self.report.as_ref();
        let data = match filter {
            None => Patterns::collect(
                records,
                &self.requests,
                report,
                group_by,
                loss,
                0..records.len(),
                |_, _| true,
            ),
            Some(f) => Patterns::collect(
                records,
                &self.requests,
                report,
                group_by,
                loss,
                f.hits.iter().map(|hit| hit.index),
                |frame, action| f.matches_choice(frame, action),
            ),
        };
        self.patterns = Some(Box::new(Page {
            description: filter.map_or_else(
                || match group_by {
                    GroupBy::Line => "All loaded hands. Groups match the postflop line, position, big blind and price in USD.".into(),
                    GroupBy::Board => "All loaded hands. Groups match the street, repeated ranks and most cards in a suit. Lines and stakes may differ.".into(),
                    GroupBy::High => "Grouped by the highest public card on each street. A ten-high flop can become a queen-high river.".into(),
                },
                |f| f.summary(records.len()),
            ),
            revision: filter.map(|f| f.revision),
            record_count: records.len(),
            scope: ui.scope_id(),
            order: data.order(rank),
            group_by,
            loss,
            choosing_loss: false,
            data,
            rank,
            start: 0,
            detail: None,
            member: 0,
        }));
    }

    pub(super) fn back_from_patterns(&mut self) -> bool {
        let Some(page) = &mut self.patterns else {
            return false;
        };
        self.focus = Some(if page.choosing_loss {
            page.choosing_loss = false;
            page.scope.with(loss::caption(page.loss))
        } else if let Some(i) = page.detail.take() {
            page.scope.with(("pattern", i))
        } else {
            let opener = page.scope.with("Decision patterns");
            self.patterns = None;
            opener
        });
        true
    }

    pub(super) fn pattern_page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        records: &[Record],
        filter: &filter::Filter,
        cursor: Cursor,
    ) -> Option<Jump> {
        let page = self.patterns.as_ref()?;
        let p = r.min;
        let filtered = page.revision.is_some();
        if page.record_count != records.len()
            || page.revision.is_some_and(|rev| rev != filter.revision)
        {
            self.show_patterns(ui, records, filtered.then_some(filter), page.group_by);
            self.focus = Some(ui.make_persistent_id("Current filter"));
            ui.ctx().request_discard("Refresh decision patterns");
            return None;
        }
        if page.choosing_loss {
            if let Some(next) = loss::choose(ui, r, page) {
                if next == page.loss {
                    self.back_from_patterns();
                } else {
                    let page = self.patterns.as_mut()?;
                    page.loss = next;
                    let mode = page.group_by;
                    self.show_patterns(ui, records, filtered.then_some(filter), mode);
                    self.focus = Some(ui.make_persistent_id(loss::caption(next)));
                }
                ui.ctx().request_discard("Filter decisions by grade");
            }
            return None;
        }
        if page.detail.is_none() {
            for (x, w, mode, name) in [
                (0., 76., GroupBy::Line, "By line"),
                (82., 90., GroupBy::Board, "By board"),
                (178., 110., GroupBy::High, "By high card"),
            ] {
                if button(
                    ui,
                    rect(p.x + x, p.y, w, 34.),
                    name,
                    (page.group_by == mode).then_some(BLUE),
                ) && mode != page.group_by
                    && !repeating(ui)
                {
                    self.show_patterns(ui, records, filtered.then_some(filter), mode);
                    self.focus = Some(ui.make_persistent_id(name));
                    ui.ctx().request_discard("Group decisions");
                    return None;
                }
            }
            for (x, w, label, current) in [
                (302., 88., "All hands", false),
                (396., 116., "Current filter", true),
            ] {
                if button(
                    ui,
                    rect(p.x + x, p.y, w, 34.),
                    label,
                    (filtered == current).then_some(MINT),
                ) && current != filtered
                    && !repeating(ui)
                {
                    self.show_patterns(ui, records, current.then_some(filter), page.group_by);
                    self.focus = Some(ui.make_persistent_id(label));
                    ui.ctx().request_discard("Switch decision patterns");
                    return None;
                }
            }
            if filtered
                && page.loss == Loss::All
                && self.add_matches(
                    ui,
                    rect(p.x + 518., p.y, 119., 34.),
                    records,
                    filter,
                    cursor,
                )
            {
                return None;
            }
        } else if let Some(i) = page.detail
            && !self.busy()
            && button(
                ui,
                rect(p.x + 354., p.y, 131., 34.),
                "Add group",
                Some(BLUE),
            )
            && !repeating(ui)
        {
            let group = &page.data.groups[i];
            let mut name = title(group, false);
            if let Pattern::Board(_, suits) = group.pattern {
                name.push_str(&format!(" · {}", suits.label()));
            }
            let draft = selection::Preview::group(records, filter, self, cursor, group, name);
            self.preview = Some(Preview::Matches(Box::new(draft)));
            self.focus = Some(ui.make_persistent_id("Add group"));
            return None;
        }
        let page = self.patterns.as_mut()?;
        let back = if page.detail.is_some() {
            "Back to patterns"
        } else if matches!(self.view, breakdown::View::All) {
            "Back to session"
        } else {
            "Breakdown"
        };
        if button(ui, rect(p.x + 647., p.y, 153., 34.), back, None) && !repeating(ui) {
            self.back_from_patterns();
            return None;
        }
        let Some(i) = page.detail else {
            if page.data.grades > 0
                && let Some(report) = &self.report
                && button(
                    ui,
                    rect(p.x, p.y + 505., 134., 34.),
                    "Retry report",
                    Some(MINT),
                )
                && !repeating(ui)
            {
                let grades: Vec<_> = page
                    .data
                    .groups
                    .iter()
                    .flat_map(|g| g.graded.iter().copied())
                    .collect();
                self.retry = retry::Drill::new(report, Some(&grades));
                self.focus = Some(ui.make_persistent_id("Retry report"));
                return None;
            }
            if let Some(i) = page.overview(ui, r, records, &mut self.focus) {
                page.detail = Some(i);
                page.member = 0;
                self.focus = Some(ui.make_persistent_id("Back to patterns"));
            }
            return None;
        };
        let group = &page.data.groups[i];
        if let Some(report) = &self.report
            && !group.graded.is_empty()
            && button(
                ui,
                rect(p.x + 493., p.y, 144., 34.),
                "Retry graded",
                Some(MINT),
            )
            && !repeating(ui)
        {
            self.retry = retry::Drill::new(report, Some(&group.graded));
            self.focus = Some(ui.make_persistent_id("Retry graded"));
            return None;
        }
        let row = detail(
            ui,
            r,
            (group, page.loss),
            &mut page.member,
            records,
            filter,
            &mut self.focus,
        )?;
        let choice = &group.rows[row];
        self.focus = Some(ui.make_persistent_id(("member", row)));
        Some(match choice.request {
            Some(item) => Jump::Request(item),
            None => Jump::Replay(
                choice.hand,
                Cursor {
                    street: group.street as usize,
                    action: choice.action,
                },
            ),
        })
    }
}

fn cash(cents: i64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

fn title(g: &Group, full: bool) -> String {
    let (position, price) = match g.pattern {
        Pattern::Line {
            position, price, ..
        } => (position, price),
        Pattern::Board(ranks, _) => return format!("{:?} · {}", g.street, ranks.label()),
        Pattern::High(high) => return format!("{:?} · {}", g.street, high.label()),
    };
    let pos = match position {
        (1, 2) if full => "Out of position".into(),
        (2, 2) if full => "In position".into(),
        (1, 2) => "OOP".into(),
        (2, 2) => "IP".into(),
        (seat, n) => format!("Seat order {seat}/{n}"),
    };
    let price = if price == 0 {
        "Free to check".into()
    } else {
        format!("{} to call", cash(price))
    };
    format!("{:?} · {pos} · {price}", g.street)
}

fn hand(record: &Record) -> &Hand {
    let Outcome::Replayed { hand } = &record.outcome else {
        unreachable!("replayed choice")
    };
    hand
}

fn line(g: &Group, records: &[Record], full: bool) -> String {
    let Pattern::Line { blind, .. } = g.pattern else {
        let unit = if g.hands == 1 { "hand" } else { "hands" };
        let mut summary = format!("{} {unit}", g.hands);
        if let Pattern::Board(_, suits) = g.pattern {
            summary = format!("{} · {summary}", suits.label());
        }
        if full {
            summary.push_str(". The group uses public cards through this street. It can include different stakes, prices and positions. Each decision counts once, even when you acted twice in a hand.");
        }
        return summary;
    };
    let choice = &g.rows[0];
    let hand = hand(&records[choice.hand]);
    let mut parts = Vec::new();
    for frame in &hand.streets[1..=g.street as usize] {
        let current = frame.street == g.street;
        if !full && !current {
            continue;
        }
        let actions = if current {
            &frame.actions[..choice.action]
        } else {
            &frame.actions[..]
        };
        let mut steps = Vec::new();
        for a in actions {
            let who = if Some(a.seat) == hand.hero {
                "You".into()
            } else {
                match position(hand, frame.street, a.seat) {
                    (_, 2) => "They".into(),
                    (order, _) => format!("P{order}"),
                }
            };
            let action = replay::describe_in(a, cash).to_lowercase();
            steps.push(format!("{who} {action}"));
        }
        if steps.is_empty() {
            steps.push("First to act".into());
        }
        let text = steps.join("  /  ");
        if !full {
            return text;
        }
        parts.push(format!("{:?}   {text}", frame.street));
    }
    format!("Big blind {}    ·    {}", cash(blind), parts.join("\n"))
}

fn pages(ui: &Ui, r: Rect, start: &mut usize, len: usize) -> bool {
    if len <= PAGE {
        return false;
    }
    let p = r.min;
    let previous = *start;
    if *start > 0 && button(ui, rect(p.x + 517., p.y + 505., 91., 34.), "Previous", None) {
        *start -= PAGE;
    }
    if *start + PAGE < len && button(ui, rect(p.x + 716., p.y + 505., 84., 34.), "Next", None) {
        *start += PAGE;
    }
    let number = format!("{} / {}", *start / PAGE + 1, len.div_ceil(PAGE));
    right(ui, p + vec2(702., 522.), number, 14., TEXT);
    *start != previous
}

impl Page {
    fn overview(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        records: &[Record],
        focus: &mut Option<Id>,
    ) -> Option<usize> {
        let p = r.min;
        let data = &self.data;
        let mean = if data.grades == 0 {
            "—".to_owned()
        } else {
            panel::loss(data.total / data.grades as f64)
        };
        let hands = |n| {
            if n == 1 {
                "1 hand".into()
            } else {
                format!("{n} hands")
            }
        };
        let unit = if data.opportunities == 1 {
            "choice"
        } else {
            "choices"
        };
        let counts = format!(
            "{} {unit} in {}   ·   {} graded in {}   ·   {} ungraded",
            data.opportunities,
            hands(data.hands),
            data.grades,
            hands(data.graded_hands),
            data.opportunities - data.grades
        );
        let excluded = format!(
            "Excluded   ·   Replay errors {}   ·   Repeat hands {}   ·   Unknown hero {}   ·   Missing price {}",
            data.errors, data.repeats, data.unknown_hero, data.missing_price
        );
        fit(ui, rect(p.x, p.y + 43., 580., 24.), &counts, 16., TEXT);
        right(
            ui,
            p + vec2(800., 55.),
            format!("Mean per grade   {mean}"),
            15.,
            MINT,
        );
        fit(ui, rect(p.x, p.y + 66., 800., 24.), &excluded, 14., MUTED);
        readout(ui, rect(p.x, p.y + 40., 800., 50.), "coverage", || {
            format!(
                "Decision patterns. {}. {counts}. Mean per grade {mean}. {excluded}",
                self.description.trim_end_matches('.')
            )
        });
        if button(
            ui,
            rect(p.x, p.y + 103., 137., 35.),
            loss::caption(self.loss),
            (self.loss != Loss::All).then_some(BLUE),
        ) && !repeating(ui)
        {
            self.choosing_loss = true;
            let chosen = Loss::OPTIONS.iter().position(|&l| l == self.loss).unwrap();
            *focus = Some(ui.make_persistent_id(("loss filter", chosen)));
            ui.ctx().request_discard("Show available decision counts");
            return None;
        }
        label(ui, p + vec2(156., 121.), "Rank by", 14., MUTED);
        for (i, (rank, name)) in [
            (Rank::Frequency, "Most frequent"),
            (Rank::Total, "Total loss"),
            (Rank::Mean, "Mean per grade"),
            (Rank::Largest, "Largest loss"),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                rect(p.x + 224. + i as f32 * 146., p.y + 103., 138., 35.),
                name,
                (self.rank == rank).then_some(MINT),
            ) && rank != self.rank
            {
                self.rank = rank;
                self.order = data.order(rank);
                self.start = 0;
            }
        }
        let column = match self.group_by {
            GroupBy::Line => "Postflop opportunity",
            GroupBy::Board => "Board when you acted",
            GroupBy::High => "Highest card on the board",
        };
        label(ui, p + vec2(12., 162.), column, 14., MUTED);
        for (x, name) in [
            (352., "Seen"),
            (424., "Graded"),
            (520., "Total bb"),
            (606., "Mean bb"),
            (700., "Max bb"),
        ] {
            right(ui, p + vec2(x, 162.), name, 14., MUTED);
        }
        if self.order.is_empty() {
            heading(
                ui,
                r.center() - vec2(225., 0.),
                if self.loss != Loss::All {
                    "No choices match. Change the loss filter."
                } else if self.revision.is_some() {
                    "No matching postflop choices for Hero"
                } else {
                    "No known postflop decisions for Hero"
                },
                19.,
                TEXT,
            );
        }
        for (slot, &i) in self.order[self.start..].iter().take(PAGE).enumerate() {
            let g = &data.groups[i];
            let tile = rect(p.x, p.y + 181. + slot as f32 * 58., 800., 54.);
            ui.painter().rect_filled(tile, 7, WELL);
            let at = |x| tile.min + vec2(x, 27.);
            let name = title(g, false);
            fit(
                ui,
                rect(tile.left() + 12., tile.top() + 3., 285., 24.),
                &name,
                16.,
                TEXT,
            );
            let prefix = match self.group_by {
                GroupBy::Line => format!("Line {} · {}", i + 1, line(g, records, false)),
                GroupBy::Board | GroupBy::High => line(g, records, false),
            };
            fit(
                ui,
                rect(tile.left() + 12., tile.top() + 26., 285., 23.),
                &prefix,
                14.,
                MUTED,
            );
            let n = g.rows.len();
            let graded = g.graded.len();
            right(ui, at(424.), format!("{graded}/{n}"), 15., TEXT);
            let values = [Rank::Frequency, Rank::Total, Rank::Mean, Rank::Largest].map(|rank| {
                let value = match g.value(rank) {
                    None => "—".into(),
                    Some(_) if rank == Rank::Frequency => n.to_string(),
                    Some(v) => panel::amount(v),
                };
                (value, if rank == self.rank { MINT } else { TEXT })
            });
            for (x, (value, color)) in [352., 520., 606., 700.].into_iter().zip(&values) {
                right(ui, at(x), value, 15., *color);
            }
            let area = rect(tile.left() + 718., tile.top() + 10., 72., 34.);
            let b = keyed_button(ui, area, "Details", None, ("pattern", i));
            b.widget_info(|| {
                let stats = if graded == 0 {
                    "No grades".into()
                } else {
                    format!(
                        "EV loss in big blinds. Total {}, mean {}, largest {}",
                        values[1].0, values[2].0, values[3].0
                    )
                };
                let description =
                    format!("Details. {name}. {prefix}. {graded} of {n} graded. {stats}");
                WidgetInfo::labeled(Role::Button, true, description)
            });
            if b.clicked() && !repeating(ui) {
                return Some(i);
            }
        }
        fit(
            ui,
            rect(p.x, p.y + 478., 800., 24.),
            &self.description,
            14.,
            TEXT,
        );
        if data.grades == 0 {
            label(
                ui,
                p + vec2(0., 522.),
                if data.opportunities == 0 {
                    "Select All hands or change your filters to look for choices."
                } else {
                    "A dash means no grade. Open Details to queue decisions."
                },
                14.,
                MUTED,
            );
        } else {
            let count = if data.grades == 1 {
                "1 grade".into()
            } else {
                format!("{} grades", data.grades)
            };
            let note = format!("{count} across all pages. A dash means no grade.");
            fit(
                ui,
                rect(p.x + 144., p.y + 507., 362., 30.),
                &note,
                14.,
                MUTED,
            );
        }
        if pages(ui, r, &mut self.start, self.order.len()) {
            *focus = Some(ui.make_persistent_id(("pattern", self.order[self.start])));
        }
        None
    }
}

fn reason(missing: &Missing) -> &'static str {
    match missing {
        Missing::Omitted(r) => selection::omission(*r),
        Missing::Wager(WagerIssue::OverStack) => "Over effective stack",
        Missing::Wager(WagerIssue::Precision) => "Solver precision limit",
        Missing::Wager(WagerIssue::Raises) => "Too many raises",
        Missing::Other(message) => message,
    }
}

fn detail(
    ui: &mut Ui,
    r: Rect,
    (g, loss): (&Group, Loss),
    start: &mut usize,
    records: &[Record],
    filter: &filter::Filter,
    focus: &mut Option<Id>,
) -> Option<usize> {
    let p = r.min;
    let name = title(g, true);
    fit(ui, rect(p.x, p.y, 348., 34.), &name, 18., TEXT);
    let area = rect(p.x, p.y + 41., 800., 68.);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
    inner.shrink_clip_rect(area);
    ScrollArea::vertical()
        .id_salt((
            "public line",
            g.rows[0].hand,
            g.street as u8,
            g.rows[0].action,
        ))
        .show(&mut inner, |ui| {
            let mut summary = line(g, records, true);
            if loss != Loss::All {
                summary = format!("{}    ·    {summary}", loss::caption(loss));
            }
            ui.add(Label::new(RichText::new(summary).size(14.).color(MUTED)).wrap());
        });
    let n = g.rows.len();
    let responses = RESPONSES
        .into_iter()
        .zip(g.responses)
        .filter(|(_, count)| *count > 0)
        .map(|(action, count)| format!("{action} {count}/{n}"))
        .collect::<Vec<_>>()
        .join("    ·    ");
    let g_count = g.graded.len();
    let hands = if g.graded_hands == 1 { "hand" } else { "hands" };
    let coverage = format!(
        "Graded {g_count} of {n}   ·   {} graded {hands}",
        g.graded_hands
    );
    let observed = format!("Recorded    {responses}");
    let width = ui
        .painter()
        .layout_no_wrap(coverage.clone(), FontId::proportional(15.), MINT)
        .size()
        .x;
    fit(
        ui,
        rect(p.x, p.y + 111., 788. - width, 31.),
        &observed,
        16.,
        TEXT,
    );
    right(ui, p + vec2(800., 127.), &coverage, 15., MINT);
    readout(ui, rect(p.x, p.y + 110., 800., 36.), "observed", || {
        format!("{observed}. {coverage}")
    });
    label(ui, p + vec2(10., 164.), "Source hand", 14., MUTED);
    label(ui, p + vec2(186., 164.), "Board", 14., MUTED);
    label(ui, p + vec2(338., 164.), "Your move", 14., MUTED);
    label(
        ui,
        p + vec2(503., 164.),
        "EV loss or why ungraded",
        14.,
        MUTED,
    );
    for (slot, i) in (*start..n).take(PAGE).enumerate() {
        let choice = &g.rows[i];
        let record = &records[choice.hand];
        let source = hand(record);
        let frame = &source.streets[g.street as usize];
        let a = &frame.actions[choice.action];
        let role = if a.seat == source.button {
            " · BTN"
        } else {
            match source.streets[0]
                .actions
                .iter()
                .find(|x| x.seat == a.seat)
                .map(|x| &x.kind)
            {
                Some(history::Kind::SmallBlind) => " · SB",
                Some(history::Kind::BigBlind) => " · BB",
                _ => "",
            }
        };
        let id = hand_id(record);
        let action = replay::describe_in(a, cash);
        let (status, color) = match &choice.result {
            Ok(value) => (panel::loss(*value), MINT),
            Err(missing) => (reason(missing).to_owned(), GOLD),
        };
        let tile = rect(p.x, p.y + 181. + slot as f32 * 54., 800., 50.);
        ui.painter().rect_filled(tile, 7, WELL);

        fit(
            ui,
            rect(tile.left() + 10., tile.top() + 4., 168., 22.),
            &format!("{id}{role}"),
            15.,
            TEXT,
        );
        fit(
            ui,
            rect(tile.left() + 10., tile.top() + 24., 168., 22.),
            &format!("Record {} · Step {}", choice.hand + 1, choice.action + 1),
            13.,
            MUTED,
        );
        let mut cards = [0; 5];
        let board = &mut cards[..frame.board.len()];
        for (index, (name, value)) in frame.board.iter().zip(board.iter_mut()).enumerate() {
            *value = parse_card(name).expect("verified public card");
            let left = tile.left() + 186. + index as f32 * 28.;
            card(ui, rect(left, tile.top() + 6., 24., 36.), *value);
        }
        fit(
            ui,
            rect(tile.left() + 338., tile.top() + 4., 155., 42.),
            &action,
            15.,
            TEXT,
        );
        fit(
            ui,
            rect(tile.left() + 503., tile.top() + 4., 190., 42.),
            &status,
            15.,
            color,
        );
        let show = if choice.request.is_some() {
            "Inspect"
        } else {
            "Replay"
        };
        let b = keyed_button(
            ui,
            rect(tile.left() + 704., tile.top() + 8., 86., 34.),
            show,
            None,
            ("member", i),
        );
        b.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!(
                    "{show} {id}. Step {}. {action}. {status}. Board, {}",
                    choice.action + 1,
                    card_names(board)
                ),
            )
        });
        if b.clicked() && !repeating(ui) {
            return Some(i);
        }
    }
    label(
        ui,
        p + vec2(0., 469.),
        if g.rows.iter().any(|r| r.request.is_some()) {
            "Inspect shows the saved ranges for each item. Grades use half-pot and recorded sizes, with no rake."
        } else {
            "Replay opens the recorded step. Queue a supported heads-up decision in Review to get a grade."
        },
        14.,
        TEXT,
    );
    label(
        ui,
        p + vec2(0., 493.),
        "Loss includes modeled later play. Adding losses across decisions does not measure cash lost.",
        14.,
        MUTED,
    );
    if filter.active() {
        label(
            ui,
            p + vec2(0., 522.),
            "Opening a hand outside your filter clears the filter.",
            14.,
            GOLD,
        );
    }
    if pages(ui, r, start, n) {
        *focus = Some(ui.make_persistent_id(("member", *start)));
    }
    None
}
