//! cargo run --release --example omaha_calls
//! cargo run --release --example omaha_calls -- 2c7d9hJsQs 4096 2
//! The optional width is the number of hands per seat or "all".

use chop_solver::cards::{Card, card_name, parse_board};
use std::{hint::black_box, sync::atomic::AtomicBool, time::Instant};
use wsolver::equity::omaha::call::{Price, chart};

const SAMPLES: usize = 9;
const BOARDS: [&str; 3] = ["2c7d9hJsQs", "Kh2sAs6cKc", "9s8s7s6s5s"];
const WIDTHS: [&str; 5] = ["64", "512", "1024", "4096", "all"];

// Shuffle the live hands once in a reproducible order, then give the
// bettor half of the caller's range plus the same number of fresh hands.
fn inputs(board: &str, width: &str) -> Result<[String; 2], String> {
    if width == "all" {
        return Ok(["*".into(), "*".into()]);
    }
    let n = width
        .parse::<usize>()
        .ok()
        .filter(|n| (64..=4096).contains(n))
        .ok_or("Expected a width from 64 to 4096 or all")?;
    let dead = parse_board(board)?;
    if dead.len() != 5 {
        return Err("Expected a river board".into());
    }
    let deck = (0..52).filter(|c| !dead.contains(c)).collect::<Vec<Card>>();
    let mut hands = Vec::with_capacity(178_365);
    for (i, &a) in deck.iter().enumerate() {
        for (j, &b) in deck[..i].iter().enumerate() {
            for (k, &c) in deck[..j].iter().enumerate() {
                for &d in &deck[..k] {
                    hands.push([a, b, c, d]);
                }
            }
        }
    }
    let mut state = 981817u64;
    for i in (1..hands.len()).rev() {
        state = state.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(13);
        hands.swap(i, state as usize % (i + 1));
    }
    Ok([0, n / 2].map(|start| {
        hands[start..start + n]
            .iter()
            .enumerate()
            .map(|(i, cards)| format!("{}:0.{}", cards.map(card_name).concat(), i % 9 + 1))
            .collect::<Vec<_>>()
            .join(",")
    }))
}

fn measure(board: &str, width: &str, threads: usize) -> Result<(), String> {
    let [a, b] = inputs(board, width)?;
    let stop = AtomicBool::new(false);
    let price = Price::new(100., 100.)?;
    let mut builds = [0; SAMPLES];
    let mut scans = [0; SAMPLES];
    let mut rows = 0;
    for i in 0..SAMPLES {
        let start = Instant::now();
        let report = chart(board, [&a, &b], threads, &stop)?.ok_or("Stopped")?;
        black_box(&report);
        builds[i] = start.elapsed().as_nanos();
        rows = report.rows.len();

        // Visit every supported hand. This sum prevents dead code elimination.
        // Use individual prices for comparison, never this unweighted sum.
        let start = Instant::now();
        let sum = report
            .rows
            .iter()
            .filter_map(|r| r.outcome)
            .map(|o| price.value(o))
            .sum::<f64>();
        black_box(sum);
        scans[i] = start.elapsed().as_nanos();
    }
    builds.sort_unstable();
    scans.sort_unstable();
    println!(
        "{board},{rows},{threads},{},{}",
        builds[SAMPLES / 2],
        scans[SAMPLES / 2]
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    println!("board,hands_per_seat,threads,build_ns,price_scan_ns");
    match args.as_slice() {
        [] => {
            for board in BOARDS {
                for width in WIDTHS {
                    for threads in [1, 2] {
                        measure(board, width, threads)?;
                    }
                }
            }
            Ok(())
        }
        [board, width, threads] => measure(
            board,
            width,
            threads.parse().map_err(|_| "Expected worker count")?,
        ),
        _ => Err("Expected no arguments or BOARD WIDTH THREADS".into()),
    }
}
