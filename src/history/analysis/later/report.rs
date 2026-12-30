//! Optional CLI reports next to the original Native grade.
use super::{Analysis, Choice, Input, Report, Stop, choices};
use chop_solver::tree::Kind;
use serde::Serialize;
use std::sync::atomic::AtomicBool;

pub(crate) struct Plan {
    methods: Vec<Choice>,
    tight: bool,
}

pub(crate) fn parse(args: &[String]) -> Result<Plan, String> {
    let (args, tight) = match args {
        [before @ .., flag] if flag == "--tight" => (before, true),
        _ => (args, false),
    };
    let find = |key: &str| {
        choices().find(|m| key == m.key).ok_or_else(|| {
            format!(
                "unknown later-play method {key:?}. Choose one of {}",
                choices().map(|m| m.key).collect::<Vec<_>>().join(", ")
            )
        })
    };
    let methods = match args {
        [] if !tight => vec![],
        [flag, key] if flag == "--later" && key == "all" => choices().collect(),
        [flag, key] if flag == "--later" => vec![find(key)?],
        [flag, key, second, other] if flag == "--later" && second == "--versus" => {
            if key == "all" || other == "all" {
                return Err("use --later all on its own or name two methods with --versus".into());
            }
            let pair = vec![find(key)?, find(other)?];
            if key == other {
                return Err("choose two different methods for --versus".into());
            }
            pair
        }
        _ => return Err(
            "expected analyze HISTORY REQUEST.json [--later METHOD [--versus METHOD] [--tight]] or --later all [--tight]"
                .into(),
        ),
    };
    Ok(Plan { methods, tight })
}

#[derive(Serialize)]
struct Comparison<'a> {
    native: &'a Analysis,
    later: Vec<Run>,
}

#[derive(Serialize)]
struct Run {
    method: &'static str,
    method_key: &'static str,
    first_average: u32,
    #[serde(flatten)]
    result: ResultRow,
}

#[derive(Serialize)]
#[serde(untagged)]
enum ResultRow {
    Priced {
        status: &'static str,
        stopped: Stop,
        iterations: u32,
        averaged_rounds: u32,
        target_exploitability: f32,
        exploitability_pct: f64,
        wall_seconds: f64,
        estimated_bytes: usize,
        root_ev_bb: [f64; 2],
        observed_index: usize,
        own_reach: f32,
        compatible_reach: f64,
        joint_probability: f64,
        actions: Vec<Move>,
    },
    Unavailable {
        status: &'static str,
        reason: String,
    },
}

#[derive(Serialize)]
struct Move {
    kind: Kind,
    to_bb: f32,
    probability: f32,
    values: Option<Prices>,
}

#[derive(Serialize)]
struct Prices {
    average_ev_bb: f32,
    average_loss_bb: f64,
    best_later_ev_bb: f32,
    best_later_loss_bb: f64,
}

fn measurement(m: Choice, r: Report) -> ResultRow {
    let p = r.progress;
    let actions = r
        .actions
        .into_iter()
        .map(|a| Move {
            kind: a.action.kind,
            to_bb: a.action.amount,
            probability: a.frequency,
            values: a.values.map(|v| Prices {
                average_ev_bb: v.profile,
                average_loss_bb: v.profile_loss,
                best_later_ev_bb: v.best_later,
                best_later_loss_bb: v.best_later_loss,
            }),
        })
        .collect();
    ResultRow::Priced {
        status: if r.stop == Stop::Target {
            "measured"
        } else {
            "provisional"
        },
        stopped: r.stop,
        iterations: p.iterations,
        averaged_rounds: m.trial.averaged_rounds(p.iterations),
        target_exploitability: r.target,
        exploitability_pct: p.exploitability_pct,
        wall_seconds: r.wall_seconds,
        estimated_bytes: r.estimated_bytes,
        root_ev_bb: p.ev,
        observed_index: r.recorded,
        own_reach: r.own,
        compatible_reach: r.compatible,
        joint_probability: r.joint,
        actions,
    }
}

pub(crate) fn encode(grade: &Analysis, plan: Plan) -> Result<String, String> {
    if plan.methods.is_empty() {
        return serde_json::to_string(grade).map_err(|e| e.to_string());
    }
    // One shared model. Release the trainer before allocating the next method.
    let input = Input::from_grade(grade);
    let input = if plan.tight {
        input.and_then(Input::tighter)
    } else {
        input
    };
    let cancel = AtomicBool::new(false);
    let later = plan
        .methods
        .iter()
        .map(|&m| {
            let result = match &input {
                Ok(i) => i.run(m.trial, &cancel),
                Err(reason) => Err(reason.clone()),
            };
            Run {
                method: m.title,
                method_key: m.key,
                first_average: m.trial.first_average(),
                result: match result {
                    Ok(r) => measurement(m, r),
                    Err(reason) => ResultRow::Unavailable {
                        status: "unavailable",
                        reason,
                    },
                },
            }
        })
        .collect();
    serde_json::to_string(&Comparison {
        native: grade,
        later,
    })
    .map_err(|e| e.to_string())
}
