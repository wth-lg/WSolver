//! A draft holds indices into this import. Only confirmation creates requests.
mod picker;
mod view;
use super::*;
use chop_solver::range::{Combo, parse_range};
use history::{
    analysis::{WagerIssue, wager_issue},
    review::{Position, Reason},
};

pub(super) const STREETS: [Street; 3] = [Street::Flop, Street::Turn, Street::River];

pub(super) struct Preview {
    street: usize,
    editor_street: usize,
    group: Option<String>,
    drafts: [Draft; STREETS.len()],
    picker: Option<picker::Picker>,
    reset_fields: bool,
    reset_scroll: bool,
}

#[derive(Default)]
struct Draft {
    ranges: [String; 2],
    saved: Option<(String, models::Library)>,
    rows: Vec<Row>,
    error: Option<String>,
}

struct Row {
    hand: usize,
    decision: Option<usize>,
    step: Option<usize>,
    skip: Option<&'static str>,
    range_issue: Option<&'static str>,
    checked: bool,
}

impl Row {
    fn choice(
        hand: usize,
        cursor: Cursor,
        review: &Review,
        filter: &filter::Filter,
        queue: &Queue,
    ) -> Self {
        let decision = review
            .decisions
            .binary_search_by_key(&cursor, Cursor::at)
            .ok();
        let skip = match decision {
            Some(i) => exclusion(filter, queue, hand, i, &review.decisions[i]),
            None => Some(
                review
                    .omissions
                    .iter()
                    .find(|o| o.street as usize == cursor.street)
                    .map_or("Outside Review model", |o| omission(o.reason)),
            ),
        };
        Self {
            hand,
            decision,
            step: Some(cursor.action),
            skip,
            range_issue: None,
            checked: true,
        }
    }

    fn reason(&self) -> Option<&'static str> {
        self.skip.or(self.range_issue)
    }

    fn selected(&self) -> Option<usize> {
        self.decision
            .filter(|_| self.checked && self.reason().is_none())
    }
}

impl Preview {
    pub(super) fn new(
        records: &[Record],
        filter: &filter::Filter,
        queue: &Queue,
        cursor: Cursor,
    ) -> Self {
        let street = filter.street().map_or(cursor.street, |s| s as usize);
        let mut draft = Self::blank(street, cursor.street);
        draft.collect(records, filter, queue);
        draft
    }

    fn blank(street: usize, editor_street: usize) -> Self {
        Self {
            street: STREETS
                .into_iter()
                .position(|s| s as usize == street)
                .unwrap_or(STREETS.len() - 1),
            editor_street,
            group: None,
            drafts: Default::default(),
            picker: None,
            reset_fields: true,
            reset_scroll: true,
        }
    }

    pub(super) fn group(
        records: &[Record],
        filter: &filter::Filter,
        queue: &Queue,
        cursor: Cursor,
        group: &history::batch::patterns::Group,
        title: String,
    ) -> Self {
        let mut draft = Self::blank(group.street as usize, cursor.street);
        draft.group = Some(title);
        let rows = &mut draft.drafts[draft.street].rows;
        for choice in &group.rows {
            let review = records[choice.hand]
                .review
                .as_ref()
                .expect("grouped replay");
            let at = Cursor {
                street: group.street as usize,
                action: choice.action,
            };
            rows.push(Row::choice(choice.hand, at, review, filter, queue));
        }
        draft.validate(records);
        draft
    }

    pub(super) fn back(&mut self) -> bool {
        self.picker.take().is_some()
    }

    fn collect(&mut self, records: &[Record], filter: &filter::Filter, queue: &Queue) {
        self.reset_scroll = true;
        let street = STREETS[self.street];
        let rows = &mut self.drafts[self.street].rows;
        // The import and queue cannot change while this draft is open.
        // Reuse the checkboxes when returning to a street.
        if !rows.is_empty() {
            return;
        }
        if filter.street().is_some_and(|s| s != street) {
            return;
        }
        for hit in &filter.hits {
            let hand = hit.index;
            let record = &records[hand];
            let review = record.review.as_ref();
            let reason = || match review {
                None => "Replay error",
                Some(_) if filter.repeated(hand) => "Duplicate hand",
                Some(r) => match r
                    .omissions
                    .iter()
                    .find(|o| o.street == street || o.reason == Reason::NoPostflop)
                {
                    Some(o) => omission(o.reason),
                    None if filter.targets_action() => "No matching hero action",
                    None => "No hero choice here",
                },
            };
            let before = rows.len();
            if let (Outcome::Replayed { hand: source }, Some(review)) = (&record.outcome, review)
                && let Some(frame) = source.streets.get(street as usize)
            {
                for (action, a) in frame.actions.iter().enumerate() {
                    if Some(a.seat) != source.hero
                        || a.to_call.is_none()
                        || !filter.matches_choice(frame, action)
                    {
                        continue;
                    }
                    let cursor = Cursor {
                        street: street as usize,
                        action,
                    };
                    rows.push(Row::choice(hand, cursor, review, filter, queue));
                }
            }
            if rows.len() == before {
                rows.push(Row {
                    hand,
                    decision: None,
                    step: None,
                    skip: Some(reason()),
                    range_issue: None,
                    checked: false,
                });
            }
        }
        self.validate(records);
    }

    // Parse each shared range once per edit. Filtering dead cards here is equivalent
    // to passing the decision board to parse_range, which removes them after parsing.
    fn validate(&mut self, records: &[Record]) {
        let draft = &mut self.drafts[self.street];
        let ranges = parse(&draft.ranges);
        for row in &mut draft.rows {
            if let Some(i) = row.decision
                && row.skip.is_none()
            {
                let d = &records[row.hand].review.as_ref().unwrap().decisions[i];
                row.range_issue = match &ranges {
                    Ok(r) => range_issue(d, r),
                    Err(_) => Some("Check ranges"),
                };
            }
        }
        draft.error = ranges.err();
    }

    pub(super) fn requests(&self) -> impl Iterator<Item = Request> {
        let draft = &self.drafts[self.street];
        draft
            .rows
            .iter()
            .filter_map(|row| Some(request(row.hand, row.selected()?, &draft.ranges)))
    }
}

// analysis::grade checks the exact hero combo and a compatible opponent again at solve time.
pub(super) fn range_issue(d: &Decision, ranges: &[Vec<Combo>; 2]) -> Option<&'static str> {
    let seat = usize::from(d.hero == Position::Ip);
    let cards = d.hero_cards.each_ref().map(|s| parse_card(s).unwrap());
    let Some(hero) = ranges[seat]
        .iter()
        .find(|h| h.weight > 0. && cards.iter().all(|&c| h.holds(c)))
    else {
        return Some(["Outside OOP range", "Outside IP range"][seat]);
    };
    let live = ranges[1 - seat].iter().any(|h| {
        !hero.overlaps(h)
            && hero.weight * h.weight > 0.
            && d.board.iter().all(|c| !h.holds(parse_card(c).unwrap()))
    });
    (!live).then_some("No legal opponent")
}

pub(super) fn exclusion(
    filter: &filter::Filter,
    queue: &Queue,
    hand: usize,
    i: usize,
    d: &Decision,
) -> Option<&'static str> {
    if filter.repeated(hand) {
        Some("Duplicate hand")
    } else if queue.index(hand, i).is_some() {
        Some("Already queued")
    } else {
        wager_issue(d).map(|issue| match issue {
            WagerIssue::OverStack => "Over effective stack",
            WagerIssue::Precision => "Solver precision limit",
            WagerIssue::Raises => "Too many raises",
        })
    }
}

pub(super) fn omission(reason: Reason) -> &'static str {
    match reason {
        Reason::NoPostflop => "Preflop only",
        Reason::NoDealtHero => "No dealt cards",
        Reason::HeroFolded => "Already folded",
        Reason::MultiwayAtStreetStart => "Multiway street",
        Reason::MissingPrice => "Missing price",
        Reason::EffectiveAllIn => "Unsupported all-in",
        Reason::RaiseLimit => "Too many raises",
    }
}

pub(super) fn parse(ranges: &[String; 2]) -> Result<[Vec<Combo>; 2], String> {
    check_ranges(ranges)?;
    let parse = |i: usize, name| {
        parse_range(&ranges[i], &[])
            .ok()
            .filter(|r| !r.is_empty())
            .ok_or_else(|| format!("Check {name} syntax and positive weights."))
    };

    Ok([parse(0, "OOP")?, parse(1, "IP")?])
}
