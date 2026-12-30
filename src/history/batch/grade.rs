use super::{Decision, Limits, Request, Status};
use crate::history::analysis::{Grade, assess, grade_model, wager_issue};
use std::time::Instant;
use wsolver::{PreparedSolve, Stop};

const UNAVAILABLE: Status = Status::Unsupported {
    reason: "wager, precision or tree limit prevents a solve. Check analyze for details.",
};

pub(super) fn prepare(
    decision: &Decision,
    request: &Request,
    limits: &Limits,
    deadline: Instant,
) -> Result<PreparedSolve, Status> {
    let ranges = &request.assumptions;
    if !(1..=8).contains(&limits.threads) {
        return Err(Status::Failed {
            reason: "session grades require 1 to 8 threads",
        });
    }
    if ranges.oop_range.len() > 16_384 || ranges.ip_range.len() > 16_384 {
        return Err(Status::Failed {
            reason: "each range must fit in 16 KiB",
        });
    }

    // No errors quoting imported cards or ranges should reach a session report.
    let model = grade_model(decision, ranges).map_err(|error| {
        if Instant::now() >= deadline {
            return Status::BudgetExhausted;
        }
        let reason = if error.starts_with("include ") {
            "Hero outside assigned range"
        } else if error.starts_with("opponent range has no legal deal") {
            "No legal opponent after blockers"
        } else {
            "Check ranges, target and iteration limit"
        };
        Status::Failed { reason }
    })?;
    if wager_issue(decision).is_some() {
        return Err(UNAVAILABLE);
    }
    if Instant::now() >= deadline {
        return Err(Status::BudgetExhausted);
    }
    let spot = serde_json::from_value(model).map_err(|_| Status::Failed {
        reason: "Check ranges, target and iteration limit",
    })?;
    PreparedSolve::new(spot).map_err(|_| UNAVAILABLE)
}

pub(super) fn run(
    plan: PreparedSolve,
    decision: &Decision,
    limits: &Limits,
    deadline: Instant,
) -> Status {
    let solution = match plan.solve_before(deadline) {
        Ok(Some(solution)) => solution,
        Ok(None) => return Status::BudgetExhausted,
        Err(_) => return UNAVAILABLE,
    };
    let (convergence, grade) = assess(decision, &solution, limits.target_exploitability);
    if convergence.stopped != Stop::Target
        || convergence.exploitability_pct > limits.target_exploitability
    {
        return Status::MissedTarget { convergence };
    }
    match grade {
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
