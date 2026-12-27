//! Compare independent Compact solves. Retain only measurements between runs.
use serde::Serialize;
use serde_json::{Value, json};
use std::time::Instant;
use wsolver::{
    Spot, Stop, from_json,
    postflop::{Trainer, sharing::Mode, update::Schedule},
};

const METHODS: &[(Schedule, &str)] = &[
    (Schedule::Stock, "Stock"),
    (Schedule::Hs15, "HS-15"),
    (Schedule::Hs30, "HS-30"),
    (Schedule::CfrPlus, "CFR+"),
    (Schedule::DcfrPlus, "DCFR+"),
    (Schedule::Dcfr, "DCFR"),
];

#[derive(Serialize)]
struct Run {
    position: usize,
    stopped: Stop,
    iterations: u32,
    gap_pct: f64,
    gains_chips: [f64; 2],
    wall_seconds: f64,
    actual_suit_sharing: bool,
    payload_bytes: usize,
    estimated_bytes: usize,
}

fn measure(spot: Spot, schedule: Schedule, position: usize) -> Result<Run, String> {
    let cancel = false.into();
    let start = Instant::now();
    let trainer = if spot.isomorphism {
        Trainer::with_suit_sharing(spot, &cancel)?
    } else {
        Trainer::new(spot, &cancel)?
    };
    let actual_suit_sharing = trainer.storage_mode() == Mode::Suits;
    let payload_bytes = trainer.payload_bytes();
    let result = trainer.run(schedule, &cancel, |_| {})?;
    let wall_seconds = start.elapsed().as_secs_f64();
    Ok(Run {
        position,
        stopped: result.stopped,
        iterations: result.progress.iterations,
        gap_pct: result.progress.exploitability_pct,
        gains_chips: result.progress.gain,
        wall_seconds,
        actual_suit_sharing,
        payload_bytes,
        estimated_bytes: result.estimated_bytes,
    })
}

fn summary(method: &str, runs: &[Run]) -> Value {
    let hits = runs.iter().filter(|r| r.stopped == Stop::Target).count();
    let mut times: Vec<_> = runs.iter().map(|r| r.wall_seconds).collect();
    times.sort_unstable_by(f64::total_cmp);
    let mut gaps: Vec<_> = runs.iter().map(|r| r.gap_pct).collect();
    gaps.sort_unstable_by(f64::total_cmp);
    let n = times.len();
    let median = |values: &[f64]| (values[(n - 1) / 2] + values[n / 2]) / 2.;
    json!({
        "method": method,
        "target_hits": hits,
        "median_target_seconds": (hits == n).then_some(median(&times)),
        "min_wall_seconds": times[0],
        "median_wall_seconds": median(&times),
        "median_gap_pct": median(&gaps),
        "max_wall_seconds": times[n - 1],
        "runs": runs,
    })
}

pub fn compare(path: &str, args: &[String]) -> Result<String, String> {
    let repeats = match args {
        [] => 1,
        [n] if n.bytes().all(|b| b.is_ascii_digit()) => n.parse::<usize>().unwrap_or(0),
        _ => 0,
    };
    if !(1..=6).contains(&repeats) {
        return Err("compare-cfr FILE [REPEATS] expects one repeat count from 1 to 6".into());
    }
    let input = super::read_input(path)?;
    let spot: Spot = from_json(&input)?;
    let warmups = usize::from(repeats > 1);
    let mut samples: Vec<_> = METHODS
        .iter()
        .map(|_| Vec::with_capacity(repeats))
        .collect();
    for round in 0..warmups + repeats {
        let offset = round.saturating_sub(warmups);
        for position in 0..METHODS.len() {
            let index = (position + offset) % METHODS.len();
            let (schedule, name) = METHODS[index];
            let run = measure(spot.clone(), schedule, position + 1)
                .map_err(|e| format!("Compact {name}: {e}"))?;
            if round >= warmups {
                samples[index].push(run);
            }
        }
    }

    let methods: Vec<_> = METHODS
        .iter()
        .zip(samples)
        .map(|((_, name), runs)| summary(name, &runs))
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
    let report = json!({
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
    Ok(report.to_string())
}
