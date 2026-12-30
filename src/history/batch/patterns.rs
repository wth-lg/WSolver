//! Session coverage starts with the replay, including choices outside the heads-up model.
//! Requests and their optional report must belong to this same immutable import.
use super::{Record, Report, Request, Status, Street, duplicates};
use crate::history::{
    Hand, Kind, Outcome,
    analysis::{WagerIssue, wager_issue},
    board::{Board, High, Ranks, Suits},
    review::Reason,
};
use std::collections::HashMap;
use wsolver::Stop;

#[derive(Default)]
pub(crate) struct Patterns {
    pub groups: Vec<Group>,
    pub hands: usize,
    pub total: f64,
    pub opportunities: usize,
    pub grades: usize,
    pub graded_hands: usize,
    pub repeats: usize,
    pub errors: usize,
    pub unknown_hero: usize,
    pub missing_price: usize,
    pub by_loss: [usize; Loss::OPTIONS.len()],
}

#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) enum Loss {
    #[default]
    All,
    Graded,
    Ungraded,
    Tenth,
    Half,
    One,
}

impl Loss {
    pub const OPTIONS: [Self; 6] = [
        Self::All,
        Self::Graded,
        Self::Ungraded,
        Self::Tenth,
        Self::Half,
        Self::One,
    ];

    fn includes(self, result: &Result<f64, Missing>) -> bool {
        match self {
            Self::All => true,
            Self::Graded => result.is_ok(),
            Self::Ungraded => result.is_err(),
            Self::Tenth => matches!(result, Ok(v) if *v >= 0.1),
            Self::Half => matches!(result, Ok(v) if *v >= 0.5),
            Self::One => matches!(result, Ok(v) if *v >= 1.0),
        }
    }
}

pub(crate) const RESPONSES: [&str; 5] = ["Check", "Bet", "Fold", "Call", "Raise"];

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum GroupBy {
    Line,
    Board,
    High,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Pattern {
    Line {
        position: (usize, usize),
        blind: i64,
        price: i64,
    },
    Board(Ranks, Suits),
    High(High),
}

pub(crate) struct Group {
    pub street: Street,
    pub pattern: Pattern,
    pub rows: Vec<Choice>,
    pub hands: usize,
    pub graded: Vec<usize>,
    pub graded_hands: usize,
    last_graded: Option<usize>,
    pub responses: [usize; 5],
    pub total: f64,
    pub largest: f64,
}

pub(crate) struct Choice {
    pub hand: usize,
    pub action: usize,
    pub request: Option<usize>,
    pub result: Result<f64, Missing>,
}

pub(crate) enum Missing {
    Omitted(Reason),
    Wager(WagerIssue),
    Other(&'static str),
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Rank {
    #[default]
    Frequency,
    Total,
    Mean,
    Largest,
}

impl Group {
    pub fn value(&self, rank: Rank) -> Option<f64> {
        match rank {
            Rank::Frequency => Some(self.rows.len() as f64),
            _ if self.graded.is_empty() => None,
            Rank::Total => Some(self.total),
            Rank::Mean => Some(self.total / self.graded.len() as f64),
            Rank::Largest => Some(self.largest),
        }
    }

    fn add(&mut self, choice: Choice) {
        // The scan consumes all moves for a single source record before the next one.
        self.hands += usize::from(self.rows.last().is_none_or(|row| row.hand != choice.hand));
        if let (Some(item), Ok(loss)) = (choice.request, &choice.result) {
            self.graded_hands += usize::from(self.last_graded != Some(choice.hand));
            self.last_graded = Some(choice.hand);
            self.graded.push(item);
            self.total += loss;
            self.largest = self.largest.max(*loss);
        }
        self.rows.push(choice);
    }
}

/// One-based postflop action order. Only folds on earlier streets remove a seat.
pub(crate) fn position(hand: &Hand, street: Street, seat: u8) -> (usize, usize) {
    let order = |seat| (seat <= hand.button, seat);
    let mut index = 0;
    let mut count = 0;
    for player in &hand.players {
        if player
            .folded_on
            .is_some_and(|fold| (fold as usize) < street as usize)
        {
            continue;
        }
        count += 1;
        index += usize::from(order(player.seat) <= order(seat));
    }
    (index, count)
}

impl Patterns {
    pub fn order(&self, rank: Rank) -> Vec<usize> {
        let mut indices: Vec<_> = (0..self.groups.len()).collect();
        // Losses are finite and nonnegative. Unmeasured groups follow even exact zero.
        let value = |i: &usize| self.groups[*i].value(rank).unwrap_or(-1.);
        indices.sort_by(|a, b| value(b).total_cmp(&value(a)));
        indices
    }

    pub fn collect(
        records: &[Record],
        requests: &[Request],
        report: Option<&Report>,
        group_by: GroupBy,
        loss: Loss,
        indices: impl Iterator<Item = usize>,
        matches_choice: impl Fn(&crate::history::Frame, usize) -> bool,
    ) -> Self {
        let repeated = duplicates(records);
        let mut out = Self::default();
        let mut queued = HashMap::new();
        for (i, req) in requests.iter().enumerate() {
            queued
                .entry((req.hand_index, req.decision_index))
                .or_insert(i);
        }
        let mut prefixes = HashMap::new();
        let mut groups = HashMap::new();
        for index in indices {
            let record = &records[index];
            if repeated.contains_key(&index) {
                out.repeats += 1;
                continue;
            }
            let (Outcome::Replayed { hand }, Some(review)) = (&record.outcome, &record.review)
            else {
                out.errors += 1;
                continue;
            };
            let Some(hero) = hand.hero else {
                out.unknown_hero += 1;
                continue;
            };
            let before = out.grades;
            let seen = out.opportunities;
            let mut prefix = 0;
            for frame in hand.streets.iter().skip(1) {
                let street = frame.street;
                let texture = match group_by {
                    GroupBy::Line => None,
                    GroupBy::Board | GroupBy::High => {
                        let Some(board) = Board::read(&frame.board) else {
                            continue;
                        };
                        Some(if group_by == GroupBy::High {
                            Pattern::High(board.high)
                        } else {
                            Pattern::Board(board.ranks, board.suits)
                        })
                    }
                };

                for (action, a) in frame.actions.iter().enumerate() {
                    let response = match a.kind {
                        Kind::Check => 0,
                        Kind::Bet => 1,
                        Kind::Fold => 2,
                        Kind::Call => 3,
                        Kind::Raise { .. } => 4,
                        _ => continue,
                    };
                    let ours = a.seat == hero;
                    let prior = prefix;
                    let pattern = if let Some(board) = texture {
                        a.to_call.map(|_| board)
                    } else {
                        let position = position(hand, street, a.seat);
                        // Intern the ordered public postflop line. Exact payments plus previous
                        // payments determine raise-to amounts. The current response enters only
                        // the *next* prefix. Even long raise sequences use linear space.
                        let key = (
                            prefix,
                            street as u8,
                            position,
                            ours,
                            response,
                            a.amount,
                            a.all_in,
                        );
                        let next = prefixes.len() + 1;
                        prefix = *prefixes.entry(key).or_insert(next);
                        a.to_call.map(|price| Pattern::Line {
                            position,
                            blind: hand.big_blind,
                            price,
                        })
                    };
                    if !ours || !matches_choice(frame, action) {
                        continue;
                    }
                    let Some(pattern) = pattern else {
                        out.missing_price += 1;
                        continue;
                    };
                    let decision = review
                        .decisions
                        .iter()
                        .position(|d| d.street == street && d.line.len() == action);
                    let request = decision.and_then(|d| queued.get(&(index, d)).copied());
                    let result = if let Some(d) = decision {
                        grade(&review.decisions[d], request, report)
                    } else if let Some(o) = review.omissions.iter().find(|o| o.street == street) {
                        Err(Missing::Omitted(o.reason))
                    } else {
                        Err(Missing::Other("Outside Review model"))
                    };
                    // Count before filtering so switching the cutoff never depends on the last choice.
                    for (count, choice) in out.by_loss.iter_mut().zip(Loss::OPTIONS) {
                        *count += usize::from(choice.includes(&result));
                    }
                    if !loss.includes(&result) {
                        continue;
                    }
                    let key = (prior, street as u8, pattern);
                    let i = *groups.entry(key).or_insert_with(|| {
                        out.groups.push(Group {
                            street,
                            pattern,
                            rows: vec![],
                            hands: 0,
                            graded_hands: 0,
                            last_graded: None,
                            graded: vec![],
                            responses: [0; 5],
                            total: 0.,
                            largest: 0.,
                        });
                        out.groups.len() - 1
                    });
                    let group = &mut out.groups[i];
                    group.responses[response] += 1;
                    if let Ok(loss) = &result {
                        out.grades += 1;
                        out.total += loss;
                    }
                    group.add(Choice {
                        hand: index,
                        action,
                        request,
                        result,
                    });
                    out.opportunities += 1;
                }
            }
            out.hands += usize::from(out.opportunities > seen);
            out.graded_hands += usize::from(out.grades > before);
        }
        out
    }
}

fn grade(
    d: &super::Decision,
    request: Option<usize>,
    report: Option<&Report>,
) -> Result<f64, Missing> {
    if let Some(issue) = wager_issue(d) {
        return Err(Missing::Wager(issue));
    }
    let i = request.ok_or(Missing::Other("Not queued"))?;
    let report = report.ok_or(Missing::Other("Queued · not graded yet"))?;
    let reason = match &report.rows[i].status {
        Status::Graded { ev_loss_bb, .. } => return Ok(*ev_loss_bb),
        Status::MissedTarget { convergence } if convergence.stopped == Stop::Deadline => {
            "Time limit · missed target"
        }
        Status::MissedTarget { .. } => "Missed target",
        Status::Failed { reason } | Status::Unsupported { reason } => reason,
        Status::BudgetExhausted => "Session budget exhausted",
        Status::Cancelled => "Cancelled",
        Status::DuplicateHand { .. } | Status::DuplicateRequest { .. } => "Duplicate",
    };
    Err(Missing::Other(reason))
}
