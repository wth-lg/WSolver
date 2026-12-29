//! Run a single Compact method or compare independent solves.
mod solve;
pub(super) use solve::solve;

use serde::Serialize;
use serde_json::{Value, json};
use std::time::Instant;
use wsolver::{
    Spot, Stop, from_json,
    navigation::OpeningTarget,
    postflop::{
        Trainer, Trial,
        frequency::Update,
        sharing::Mode,
        update::{
            Method,
            Predictive::{Half, PcfrPlus, PdcfrPlus},
            Schedule,
            wop::FIRST_AVERAGE,
        },
    },
};

const METHODS: &[(Method, &str, &str)] = &[
    (Method::Standard(Schedule::Stock), "Stock", "stock"),
    (Method::Standard(Schedule::Hs15), "HS-15", "hs-15"),
    (Method::Standard(Schedule::Hs30), "HS-30", "hs-30"),
    (Method::Standard(Schedule::CfrPlus), "CFR+", "cfr-plus"),
    (Method::Standard(Schedule::DcfrPlus), "DCFR+", "dcfr-plus"),
    (Method::Standard(Schedule::Dcfr), "DCFR", "dcfr"),
    (Method::Predictive(PcfrPlus), "PCFR+", "pcfr-plus"),
    (Method::Predictive(PdcfrPlus), "PDCFR+", "pdcfr-plus"),
    (Method::Predictive(Half), "Half", "half"),
];

pub(super) fn keys() -> String {
    METHODS
        .iter()
        .map(|&(_, _, key)| key)
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Serialize)]
struct Run {
    position: usize,
    stopped: Stop,
    wall_seconds: f64,
    #[serde(flatten)]
    measured: Option<Measurement>,
}

pub(super) fn opening(args: &[String]) -> Result<OpeningTarget<'_>, String> {
    let [key, percent, options @ ..] = args else {
        return Err("Choose an opening action and a percentage, such as bet:10 50.".into());
    };
    let update = match options {
        [] => Update::Regret,
        [flag] if flag == "--mirror" => Update::Mirror,
        _ => return Err("Only --mirror can follow the opening action and percentage.".into()),
    };
    Ok(OpeningTarget {
        key,
        target: solve::percent(percent)?,
        update,
    })
}

#[derive(Serialize)]
struct Prices {
    achieved_frequency: f64,
    ev_chips: [f64; 2],
    best_response_ev_chips: [f64; 2],
}

#[derive(Serialize)]
struct Measurement {
    #[serde(flatten)]
    prices: Option<Prices>,
    iterations: u32,
    #[serde(flatten)]
    window: Option<Window>,
    gap_pct: f64,
    gains_chips: [f64; 2],
    actual_suit_sharing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    prediction_bytes: Option<usize>,
    payload_bytes: usize,
    estimated_bytes: usize,
}

#[derive(Serialize)]
struct Window {
    averaged_rounds: u32,
    measured_seconds: f64,
}

enum Series {
    Runs(Vec<Run>),
    OverBudget {
        required_bytes: usize,
        allowed_bytes: usize,
        prediction_bytes: usize,
    },
}

fn measure(
    series: &mut Series,
    spot: &Spot,
    method: Trial,
    position: Option<usize>,
    long: bool,
    frequency: Option<OpeningTarget<'_>>,
    start: Instant,
) -> Result<(), String> {
    // The spot and storage plan are fixed across repeats, including warmup.
    let Series::Runs(runs) = series else {
        return Ok(());
    };
    let spot = spot.clone();
    let allowed_bytes = spot.max_memory_mb << 20;
    let cancel = false.into();
    let trainer = if spot.isomorphism {
        Trainer::with_suit_sharing(spot, &cancel)?
    } else {
        Trainer::new(spot, &cancel)?
    };
    let actual_suit_sharing = trainer.storage_mode() == Mode::Suits;
    let base = method.estimated_bytes(&trainer);
    let prediction_bytes = method.predicts().then(|| base - trainer.estimated_bytes());
    let required_bytes = if let Some(f) = frequency {
        method.frequency_bytes_with(&trainer, f.update)
    } else {
        base
    };
    if required_bytes > allowed_bytes {
        *series = Series::OverBudget {
            required_bytes,
            allowed_bytes,
            prediction_bytes: prediction_bytes.unwrap_or(0),
        };
        return Ok(());
    }
    let payload_bytes = trainer.payload_bytes() + prediction_bytes.unwrap_or(0);
    let (result, prices) = if let Some(f) = frequency {
        let trial =
            method.run_frequency_with(trainer, f.key, f.target, f.update, &cancel, |_| {})?;
        let prices = Prices {
            achieved_frequency: trial.achieved,
            ev_chips: trial.report.progress.ev,
            best_response_ev_chips: trial.report.progress.best_response_ev,
        };
        (trial.report, Some(prices))
    } else {
        (method.run(trainer, &cancel, |_| {})?, None)
    };
    let wall_seconds = start.elapsed().as_secs_f64();
    let Some(position) = position else {
        return Ok(());
    };
    runs.push(Run {
        position,
        stopped: result.stopped,
        wall_seconds,
        measured: Some(Measurement {
            prices,
            iterations: result.progress.iterations,
            window: long.then(|| Window {
                averaged_rounds: method.averaged_rounds(result.progress.iterations),
                measured_seconds: result.progress.seconds,
            }),
            gap_pct: result.progress.exploitability_pct,
            gains_chips: result.progress.gain,
            actual_suit_sharing,
            prediction_bytes,
            payload_bytes,
            estimated_bytes: result.estimated_bytes,
        }),
    });
    Ok(())
}

fn summary(method: &str, series: &Series) -> Value {
    let runs = match series {
        Series::Runs(runs) => runs,
        Series::OverBudget {
            required_bytes,
            allowed_bytes,
            prediction_bytes,
        } => {
            return json!({
                "method": method,
                "status": "memory_limit",
                "required_bytes": required_bytes,
                "allowed_bytes": allowed_bytes,
                "prediction_bytes": prediction_bytes,
                "runs": [],
                "target_hits": 0,
                "median_target_seconds": null,
                "median_gap_pct": null,
                "min_wall_seconds": null,
                "median_wall_seconds": null,
                "max_wall_seconds": null,
            });
        }
    };
    let hits = runs.iter().filter(|r| r.stopped == Stop::Target).count();
    let mut times: Vec<_> = runs.iter().map(|r| r.wall_seconds).collect();
    times.sort_unstable_by(f64::total_cmp);
    let mut gaps: Vec<_> = runs
        .iter()
        .filter_map(|r| r.measured.as_ref().map(|m| m.gap_pct))
        .collect();
    gaps.sort_unstable_by(f64::total_cmp);
    let n = times.len();
    let median = |values: &[f64]| (values[(n - 1) / 2] + values[n / 2]) / 2.;
    json!({
        "method": method,
        "target_hits": hits,
        "median_target_seconds": (hits == n).then_some(median(&times)),
        "min_wall_seconds": times[0],
        "median_wall_seconds": median(&times),
        "median_gap_pct": (gaps.len() == n).then(|| median(&gaps)),
        "max_wall_seconds": times[n - 1],
        "runs": runs,
    })
}

pub fn compare(path: &str, args: &[String]) -> Result<String, String> {
    let (args, frequency) = if let Some(i) = args.iter().position(|s| s == "--frequency") {
        (&args[..i], Some(opening(&args[i + 1..])?))
    } else {
        if args.iter().any(|s| s == "--mirror") {
            return Err("Use --frequency ACTION PERCENT before --mirror.".into());
        }
        (args, None)
    };
    let (args, count, long) = match args {
        [counts @ .., flag] if flag == "--long" => (counts, METHODS.len(), true),
        [counts @ .., flag] if flag == "--predictive" => (counts, METHODS.len(), false),
        _ => (args, 6, false),
    };
    let mut methods: Vec<_> = METHODS[..count]
        .iter()
        .map(|&(m, name, _)| (Trial::Regular(m), name))
        .collect();
    if long {
        methods.push((Trial::Wop, "WOP-CFR"));
    }
    let repeats = match args {
        [] => 1,
        [n] if n.bytes().all(|b| b.is_ascii_digit()) => n.parse::<usize>().unwrap_or(0),
        _ => 0,
    };
    if !(1..=methods.len()).contains(&repeats) {
        return Err("compare-cfr FILE [REPEATS] [--predictive|--long] [--frequency ACTION PERCENT [--mirror]] expects 1 to 6 repeats, 1 to 9 with --predictive or 1 to 10 with --long".into());
    }
    let input = super::read_input(path)?;
    let spot: Spot = from_json(&input)?;
    if long && spot.max_iterations < FIRST_AVERAGE {
        return Err(format!(
            "--long needs max_iterations of at least {FIRST_AVERAGE}. WOP-CFR averages after {} rounds.",
            FIRST_AVERAGE - 1
        ));
    }
    // Validate even when every constrained allocation would be over budget.
    if let Some(f) = frequency {
        solve::check_opening(&wsolver::navigation::Tree::new(spot.clone())?, f.key)?;
    }
    let warmups = usize::from(repeats > 1);
    let mut samples: Vec<_> = methods
        .iter()
        .map(|_| Series::Runs(Vec::with_capacity(repeats)))
        .collect();
    for round in 0..warmups + repeats {
        let offset = round.saturating_sub(warmups);
        for position in 0..methods.len() {
            let index = (position + offset) % methods.len();
            let (method, name) = methods[index];
            let slot = (round >= warmups).then_some(position + 1);
            let start = Instant::now();
            let sample = &mut samples[index];
            if let Err(e) = measure(sample, &spot, method, slot, long, frequency, start) {
                if !long || e != Trainer::UNMEASURED_DEADLINE {
                    return Err(format!("Compact {name}: {e}"));
                }
                // Keep the full time spent, including any unfinished training.
                if let (Some(position), Series::Runs(runs)) = (slot, sample) {
                    runs.push(Run {
                        position,
                        stopped: Stop::Deadline,
                        wall_seconds: start.elapsed().as_secs_f64(),
                        measured: None,
                    });
                }
            }
        }
    }

    let methods: Vec<_> = methods
        .iter()
        .zip(&samples)
        .map(|((_, name), series)| summary(name, series))
        .collect();
    // Identify the exact supplied bytes without echoing the ranges or locks.
    let checksum = input.iter().fold(0xcbf29ce484222325_u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    let board: String = spot
        .board
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let mut report = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "solver": "Compact",
        "input": {
            "fnv1a64": format!("{checksum:016x}"),
            "board": board,
            "pot": spot.pot,
            "stack": spot.stack,
            "raise_cap": spot.raise_cap,
            "lock_count": spot.locks.len(),
            "requested_suit_sharing": spot.isomorphism,
            "storage": "f32",
            "threads": spot.threads,
            "max_iterations": spot.max_iterations,
            "max_seconds": spot.max_seconds.unwrap_or(60.),
            "max_memory_mb": spot.max_memory_mb,
            "target_exploitability": spot.target_exploitability,
        },
        "repeats": repeats,
        "warmups_per_method": warmups,
        "methods": methods,
    });
    if let Some(f) = frequency {
        report["opening_frequency"] = json!({"key":f.key,"target":f.target});
        if f.update == Update::Mirror {
            report["opening_frequency"]["update"] = json!("mirror");
        }
        report["best_response_scope"] = json!("opening_frequency");
    }
    Ok(report.to_string())
}
