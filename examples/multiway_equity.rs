//! Run `cargo run --release --locked --example multiway_equity`.
//! Pass BOARD RANGE1 RANGE2 [RANGE3 ...] to change the game. Use '' preflop.

use std::sync::atomic::AtomicBool;
use wsolver::equity::multiway::{Options, calculate, estimate};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let fields: Vec<_> = args.iter().map(String::as_str).collect();
    let (board, ranges) = match fields.as_slice() {
        [] => (
            "Kd 3h Ad 6h",
            &["AcAh,AsKh:0.5", "AcQs:0.5,KcQc", "QhQd,QsJd:0.25"][..],
        ),
        [board, ranges @ ..] => (*board, ranges),
    };
    let work = estimate(board, ranges)?;
    println!(
        "Candidate deals  {}   Boards per set of hands  {}",
        work.candidate_deals, work.boards_per_tuple
    );
    let start = std::time::Instant::now();
    let Some(report) = calculate(board, ranges, Options::default(), &AtomicBool::new(false))?
    else {
        return Err("Cancelled.".into());
    };
    println!(
        "Legal sets of hands  {}   Completed deals  {}   Time  {:?}",
        report.legal_tuples,
        report.deals,
        start.elapsed()
    );
    for (i, p) in report.players.iter().enumerate() {
        println!(
            "Seat {}   win {:.6}%   tie {:.6}%   loss {:.6}%   equity {:.6}%",
            i + 1,
            100. * p.win,
            100. * p.tie,
            100. * p.loss,
            100. * p.equity()
        );
    }
    Ok(())
}
