//! Compare separate and shared runouts in a family of constrained studies.
//! cargo run --locked --release --example locked_suits -- 4 3
//! Arguments are the number of workers and the odd number of timed runs per row.
//! Gap is mean gain from a permitted unilateral change, in percent of the pot.

use chop_solver::spot::Lock;
use std::time::{Duration, Instant};
use wsolver::{
    Spot, Stop, from_json,
    postflop::{Preflight, Progress, Trainer, sharing::Mode, update::Schedule},
};

const STOCK: Schedule = Schedule::Stock;
const INPUT: &[u8] = include_bytes!("locked-suits.json");

struct Run {
    wall: Duration,
    stopped: Stop,
    progress: Progress,
    storage: Mode,
    bytes: usize,
}

fn solve(spot: Spot, mode: Mode) -> Result<Run, String> {
    let cancel = &false.into();
    let start = Instant::now();
    let trainer = match mode {
        Mode::Suits => Trainer::with_suit_sharing(spot, cancel)?,
        Mode::Physical => Trainer::new(spot, cancel)?,
    };
    let storage = trainer.storage_mode();
    let result = trainer.run_with_reports(STOCK, cancel, |_| {})?.outcome;
    Ok(Run {
        wall: start.elapsed(),
        progress: result.progress,
        stopped: result.stopped,
        bytes: result.estimated_bytes,
        storage,
    })
}

fn compare(spot: &Spot, label: &str, repeats: usize) -> Result<(), String> {
    let modes = [Mode::Physical, Mode::Suits];
    let mut runs = [Vec::new(), Vec::new()];
    // One untimed warmup per mode. Alternate the order of measured pairs.
    for i in 0..=repeats {
        for index in [i % 2, 1 - i % 2] {
            let run = solve(spot.clone(), modes[index])?;
            if i > 0 {
                runs[index].push(run);
            }
        }
    }
    for (requested, mut samples) in modes.into_iter().zip(runs) {
        let quote = Preflight::new(spot.clone(), requested, &false.into())?.estimate(STOCK)?;
        samples.sort_unstable_by_key(|s| s.wall);
        let mid = &samples[repeats / 2];
        let p = mid.progress;
        if samples.iter().any(|s| {
            s.bytes != quote.with_reports_bytes
                || s.storage != quote.storage
                || s.stopped != mid.stopped
                || s.progress.iterations != p.iterations
        }) {
            return Err(format!(
                "Inconsistent estimates or stopping points for {label}"
            ));
        }
        let ms = |r: &Run| r.wall.as_secs_f64() * 1000.;
        println!(
            "{},{label},{},{},{},{requested:?},{:?},{},{},{},{:?},{:.7},{:.8},{repeats},{:.3},{:.3},{:.3}",
            spot.board,
            spot.threads,
            spot.target_exploitability,
            spot.max_iterations,
            mid.storage,
            quote.payload_bytes,
            mid.bytes,
            p.iterations,
            mid.stopped,
            p.exploitability_pct,
            p.ev[0],
            ms(&samples[0]),
            ms(mid),
            ms(&samples[repeats - 1])
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(INPUT)?;
    let mut args = std::env::args().skip(1);
    let usage = "Expected 1 to 64 workers and 1, 3, 5, 7 or 9 repeats.";
    if let Some(n) = args.next() {
        spot.threads = n.parse().map_err(|_| usage)?;
    }
    let repeats = match args.next() {
        None => 3,
        Some(n) => n.parse().map_err(|_| usage)?,
    };
    if !(1..=64).contains(&spot.threads)
        || !matches!(repeats, 1 | 3 | 5 | 7 | 9)
        || args.next().is_some()
    {
        return Err(usage.into());
    }

    let clubs = spot.locks.remove(0);
    let suited = Lock {
        hands: Some("AKs".into()),
        ..clubs.clone()
    };
    let diamonds = Lock {
        line: vec![],
        hands: Some("AdKd".into()),
        strategy: [("check".into(), 1.)].into(),
    };
    let cases = [
        ("free", vec![]),
        ("class", vec![suited]),
        ("hand", vec![clubs.clone()]),
        ("two", vec![clubs, diamonds]),
    ];
    let goal = (spot.target_exploitability, spot.max_iterations);
    println!(
        "board,rule,threads,target_pct,limit,requested,actual,payload_bytes,with_reports_bytes,rounds,stop,gap_pct,oop_ev_bb,repeats,min_ms,median_ms,max_ms"
    );
    for street in 0..2 {
        if street == 1 {
            spot.board.push_str(" 2s");
            spot.flop = None;
        }
        for (label, locks) in &cases {
            spot.locks.clone_from(locks);
            for (target, limit) in [(0., 20), goal] {
                spot.target_exploitability = target;
                spot.max_iterations = limit;
                compare(&spot, label, repeats)?;
            }
        }
    }
    Ok(())
}
