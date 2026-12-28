//! One row per requested decision, in input order. Keep the request file to
//! reproduce the ranges. Reports omit hand text, identities, cards and ranges.
pub(crate) mod patterns;

use super::{
    Record, Street,
    analysis::{ActionValue, Convergence, Grade, Limits, Request, grade_until},
    review::{Decision, Observed},
};
use chop_solver::tree::Kind;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use wsolver::{MAX_INPUT_BYTES, Stop};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub requests: Vec<Request>,
    /// Shared wall-clock budget. Defaults to 30 seconds.
    pub max_seconds: Option<f64>,
}

#[derive(Default, Serialize)]
pub struct Report {
    pub max_seconds: f64,
    pub rake_bb: f64,
    /// Later successfully replayed copies in the history, selected or not.
    pub repeated_records: usize,
    pub rows: Vec<Row>,
    pub counts: Counts,
    /// Descending loss, then original request order. Indices address both rows and requests.
    pub ranked: Vec<Ranked>,
    pub groups: Vec<Group>,
    /// None when no choice could be graded.
    pub total_ev_loss_bb: Option<f64>,
}

#[derive(Serialize)]
pub struct Row {
    pub request_index: usize,
    pub hand_index: usize,
    pub decision_index: usize,
    pub street: Option<Street>,
    pub observed: Option<Observed>,
    pub limits: Limits,
    #[serde(flatten)]
    pub status: Status,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Status {
    Graded {
        ev_loss_bb: f64,
        convergence: Convergence,
        // Keep the solver's exact menu in memory for a second attempt.
        #[serde(skip)]
        actions: Vec<ActionValue>,
        #[serde(skip)]
        observed_index: usize,
    },
    MissedTarget {
        convergence: Convergence,
    },
    Unsupported {
        reason: &'static str,
    },
    Failed {
        reason: &'static str,
    },
    DuplicateHand {
        first_hand_index: usize,
    },
    DuplicateRequest {
        first_request_index: usize,
    },
    BudgetExhausted,
    Cancelled,
}

#[derive(Default, Serialize)]
pub struct Counts {
    pub requested: usize,
    pub graded: usize,
    pub missed_target: usize,
    pub unsupported: usize,
    pub failed: usize,
    pub duplicate_hand: usize,
    pub duplicate_request: usize,
    pub budget_exhausted: usize,
    pub cancelled: usize,
}

#[derive(Serialize)]
pub struct Ranked {
    pub request_index: usize,
    pub ev_loss_bb: f64,
}

#[derive(Serialize)]
pub struct Group {
    pub street: Street,
    pub action: Kind,
    pub graded: usize,
    pub ev_loss_bb: f64,
}

fn originals(records: &[Record]) -> (HashMap<&str, usize>, usize) {
    let mut first = HashMap::new();
    let mut repeated = 0;
    for (i, record) in records.iter().enumerate() {
        if let (Some(id), Some(_)) = (&record.id, &record.review) {
            let original = first.entry(id.trim_start_matches('0')).or_insert(i);
            repeated += usize::from(*original != i);
        }
    }
    (first, repeated)
}

impl Session {
    pub fn from_json(input: &[u8]) -> Result<Self, String> {
        if input.len() > MAX_INPUT_BYTES {
            return Err("session input exceeds 1 MiB".into());
        }
        // A decoder error can quote arbitrary field names or imported data.
        serde_json::from_slice(input).map_err(|e| format!(
            "invalid session at line {}, column {}. See examples/session.json for required fields.",
            e.line(), e.column()
        ))
    }

    /// Pass replay records from one history up to 1 MiB. Only the first
    /// replayable copy of a hand and the first request per choice are eligible.
    /// Each grade runs alone with at most 8 workers, 15 seconds of training
    /// and a 1,024 MiB tree budget. Keep each range within 16 KiB.
    /// The callback sees the completed row count. A true result stops further
    /// solves. Setup, the current iteration and final evaluation may overrun.
    pub fn analyze(
        &self,
        records: &[Record],
        mut cancel: impl FnMut(usize) -> bool,
    ) -> Result<Report, String> {
        let seconds = self.max_seconds.unwrap_or(30.);
        if !(seconds > 0. && seconds <= 120.) {
            return Err("max_seconds must be positive and at most 120".into());
        }
        if !(1..=32).contains(&self.requests.len()) {
            return Err("select 1 to 32 decisions".into());
        }
        let deadline = Instant::now() + Duration::from_secs_f64(seconds);
        let (first, repeated_records) = originals(records);

        let mut report = Report {
            max_seconds: seconds,
            repeated_records,
            ..Report::default()
        };
        let mut seen = HashMap::new();
        let mut cancelled = false;
        for (i, request) in self.requests.iter().enumerate() {
            let hand_index = request.hand_index;
            let decision_index = request.decision_index;
            let record = records.get(hand_index);
            let review = record.and_then(|r| r.review.as_ref());
            let decision = review.and_then(|r| r.decisions.get(decision_index));
            let original = record
                .and_then(|r| r.id.as_deref())
                .and_then(|id| first.get(id.trim_start_matches('0')));
            let previous = *seen.entry((hand_index, decision_index)).or_insert(i);
            let limits = request.assumptions.limits();
            cancelled = cancelled || cancel(i);
            let status = if previous != i {
                Status::DuplicateRequest {
                    first_request_index: previous,
                }
            } else if record.is_none() {
                Status::Failed {
                    reason: "hand_index out of range",
                }
            } else if review.is_none() {
                Status::Failed {
                    reason: "hand could not be replayed",
                }
            } else if let Some(&first_hand_index) = original.filter(|&&index| index != hand_index) {
                Status::DuplicateHand { first_hand_index }
            } else if let Some(decision) = decision {
                if cancelled {
                    Status::Cancelled
                } else if Instant::now() >= deadline {
                    Status::BudgetExhausted
                } else {
                    evaluate(decision, request, &limits, deadline)
                }
            } else if review.is_some_and(|r| r.decisions.is_empty()) {
                Status::Unsupported {
                    reason: "no review decisions. Check replay omissions.",
                }
            } else {
                Status::Failed {
                    reason: "decision_index out of range",
                }
            };
            report.counts.record(&status);
            if let (Some(d), Status::Graded { ev_loss_bb, .. }) = (decision, &status) {
                report.record_loss(i, d, *ev_loss_bb);
            }
            report.rows.push(Row {
                request_index: i,
                hand_index,
                decision_index,
                street: decision.map(|d| d.street),
                observed: decision.map(|d| d.observed.clone()),
                limits,
                status,
            });
        }
        report
            .ranked
            .sort_by(|a, b| b.ev_loss_bb.total_cmp(&a.ev_loss_bb));
        Ok(report)
    }
}

fn evaluate(decision: &Decision, request: &Request, limits: &Limits, deadline: Instant) -> Status {
    let ranges = &request.assumptions;
    if !(1..=8).contains(&limits.threads) {
        return Status::Failed {
            reason: "session grades require 1 to 8 threads",
        };
    }
    if ranges.oop_range.len() > 16_384 || ranges.ip_range.len() > 16_384 {
        return Status::Failed {
            reason: "each range must fit in 16 KiB",
        };
    }
    let result = match grade_until(decision, ranges, Some(deadline)) {
        Ok(result) => result,
        Err(_) if Instant::now() >= deadline => return Status::BudgetExhausted,
        Err(error) => {
            // Keep imported ranges and card names out of reports.
            let reason = if error.starts_with("include ") {
                "Hero outside assigned range"
            } else if error.starts_with("opponent range has no legal deal") {
                "No legal opponent after blockers"
            } else {
                "Check ranges, target and iteration limit"
            };
            return Status::Failed { reason };
        }
    };
    let Some(convergence) = result.convergence else {
        return Status::Unsupported {
            reason: "wager, precision or tree limit prevents a solve. Check analyze for details.",
        };
    };
    if convergence.stopped != Stop::Target
        || convergence.exploitability_pct > limits.target_exploitability
    {
        return Status::MissedTarget { convergence };
    }
    match result.grade {
        // Widen before serialization so JSON rows sum at the same precision as the totals.
        Grade::Graded {
            ev_loss_bb,
            actions,
            observed_index,
            ..
        } => Status::Graded {
            ev_loss_bb: f64::from(ev_loss_bb),
            convergence,
            actions,
            observed_index,
        },
        Grade::NoGrade { reason } => Status::Unsupported {
            reason: match reason.as_str() {
                "recorded line or action is absent from the exact solver menus" => {
                    "Outside the action menu"
                }
                "the assigned ranges and strategy do not reach this decision" => {
                    "No reach at this decision"
                }
                "no compatible opponent reaches this decision with measurable weight" => {
                    "No measurable opponent reach"
                }
                _ => "Recorded action unavailable",
            },
        },
    }
}

impl Counts {
    fn record(&mut self, status: &Status) {
        self.requested += 1;
        match status {
            Status::Graded { .. } => self.graded += 1,
            Status::MissedTarget { .. } => self.missed_target += 1,
            Status::Unsupported { .. } => self.unsupported += 1,
            Status::Failed { .. } => self.failed += 1,
            Status::DuplicateHand { .. } => self.duplicate_hand += 1,
            Status::DuplicateRequest { .. } => self.duplicate_request += 1,
            Status::BudgetExhausted => self.budget_exhausted += 1,
            Status::Cancelled => self.cancelled += 1,
        }
    }
}

impl Report {
    fn record_loss(&mut self, request_index: usize, d: &Decision, ev_loss_bb: f64) {
        self.ranked.push(Ranked {
            request_index,
            ev_loss_bb,
        });
        *self.total_ev_loss_bb.get_or_insert(0.) += ev_loss_bb;
        let street = d.street;
        let action = d.observed.kind;
        if let Some(group) = self
            .groups
            .iter_mut()
            .find(|g| g.street == street && g.action == action)
        {
            group.graded += 1;
            group.ev_loss_bb += ev_loss_bb;
        } else {
            self.groups.push(Group {
                street,
                action,
                graded: 1,
                ev_loss_bb,
            });
        }
    }
}

#[cfg(test)]
#[test]
fn cancellation_preserves_the_completed_river_grade() {
    let records = super::replay(include_str!("../../examples/replay.txt"));
    let mut session = Session::from_json(include_bytes!("../../examples/session.json")).unwrap();
    session.requests.swap(0, 2);
    let single = session.requests[0].analyze(&records).unwrap();
    let Grade::Graded { ev_loss_bb, .. } = single.grade else {
        panic!("the sample river must meet its target");
    };
    let report = session.analyze(&records, |done| done == 1).unwrap();
    assert_eq!(report.total_ev_loss_bb, Some(f64::from(ev_loss_bb)));
    assert_eq!(report.ranked.len(), 1);
    assert_eq!(report.counts.cancelled, 2);
    assert_eq!(report.counts.unsupported, 1);
    assert_eq!(report.counts.duplicate_request, 1);
}
