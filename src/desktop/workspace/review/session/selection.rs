//! A draft holds indices into this import. Only confirmation creates requests.
mod view;
use super::*;
use chop_solver::{
    range::{Combo, parse_range},
    tree::Kind,
};
use history::review::Position;

const STREETS: [Street; 3] = [Street::Flop, Street::Turn, Street::River];

pub(super) struct Preview {
    street: usize,
    ranges: [String; 2],
    rows: [Vec<Row>; STREETS.len()],
    error: Option<String>,
    reset_fields: bool,
    reset_scroll: bool,
}

struct Row {
    hand: usize,
    decision: Option<usize>,
    skip: Option<&'static str>,
    range_issue: Option<&'static str>,
    checked: bool,
}

impl Row {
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
        let mut draft = Self {
            street: STREETS
                .into_iter()
                .position(|s| s as usize == cursor.street)
                .unwrap_or(STREETS.len() - 1),
            ranges: Default::default(),
            rows: Default::default(),
            error: None,
            reset_fields: true,
            reset_scroll: true,
        };
        draft.collect(records, filter, queue);
        draft
    }

    fn collect(&mut self, records: &[Record], filter: &filter::Filter, queue: &Queue) {
        self.reset_scroll = true;
        let street = STREETS[self.street];
        let rows = &mut self.rows[self.street];
        // The import and queue cannot change while this draft is open.
        // Reuse the checkboxes when returning to a street.
        if !rows.is_empty() {
            self.validate(records);
            return;
        }
        for hit in &filter.hits {
            let hand = hit.index;
            let review = records[hand].review.as_ref();
            let before = rows.len();
            for (i, d) in review.into_iter().flat_map(|r| &r.decisions).enumerate() {
                if d.street != street || (filter.targets_action() && Cursor::at(d) != hit.cursor) {
                    continue;
                }
                let skip = if filter.repeated(hand) {
                    Some("Duplicate hand")
                } else if queue.index(hand, i).is_some() {
                    Some("Already queued")
                } else {
                    wager_issue(d)
                };
                rows.push(Row {
                    hand,
                    decision: Some(i),
                    skip,
                    range_issue: None,
                    checked: true,
                });
            }
            if rows.len() == before {
                let reason = match review {
                    None => "Replay error",
                    Some(_) if filter.repeated(hand) => "Duplicate hand",
                    Some(r)
                        if r.omissions
                            .iter()
                            .any(|o| o.reason == history::review::Reason::NoPostflop) =>
                    {
                        "Preflop only"
                    }
                    Some(r) if r.omissions.iter().any(|o| o.street == street) => {
                        "Unsupported street"
                    }
                    Some(_) if filter.targets_action() => "No matching hero action",
                    _ => "No hero choice here",
                };
                rows.push(Row {
                    hand,
                    decision: None,
                    skip: Some(reason),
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
        let parse = |i: usize, name| {
            parse_range(&self.ranges[i], &[])
                .ok()
                .filter(|r| !r.is_empty())
                .ok_or_else(|| {
                    format!("Check the {name} range. Try AA,AK,88 with positive weights.")
                })
        };
        let ranges =
            check_ranges(&self.ranges).and_then(|()| Ok([parse(0, "OOP")?, parse(1, "IP")?]));
        for row in &mut self.rows[self.street] {
            if let Some(i) = row.decision
                && row.skip.is_none()
            {
                let d = &records[row.hand].review.as_ref().unwrap().decisions[i];
                row.range_issue = ranges.as_ref().ok().and_then(|r| range_issue(d, r));
            }
        }
        self.error = ranges.err();
    }

    pub(super) fn requests(&self) -> impl Iterator<Item = Request> {
        self.rows[self.street]
            .iter()
            .filter_map(|row| Some(request(row.hand, row.selected()?, &self.ranges)))
    }
}

fn wager_issue(d: &Decision) -> Option<&'static str> {
    let mut wagers = 0;
    for action in d.line.iter().chain([&d.observed]) {
        if action.to_bb > d.stack_start_bb {
            return Some("Over effective stack");
        }
        if matches!(action.kind, Kind::Bet | Kind::Raise | Kind::AllIn) {
            wagers += 1;
        }
    }
    // The analysis menu permits the opening bet and up to two raises.
    (wagers > 3).then_some("Too many raises")
}

// analysis::grade checks the exact hero combo and a compatible opponent again at solve time.
fn range_issue(d: &Decision, ranges: &[Vec<Combo>; 2]) -> Option<&'static str> {
    let seat = usize::from(d.hero == Position::Ip);
    let cards = d.hero_cards.each_ref().map(|s| parse_card(s).unwrap());
    let Some(hero) = ranges[seat]
        .iter()
        .find(|h| cards.iter().all(|&c| h.holds(c)))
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
