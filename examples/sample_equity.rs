//! Run `cargo run --release --locked --example sample_equity`.
//! Optionally add `-- BOARD RANGE1 RANGE2 ...`. Use '' for preflop.
use std::sync::atomic::AtomicBool;
use wsolver::equity::multiway::sample::{Options, Stop, calculate};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let fields: Vec<_> = args.iter().map(String::as_str).collect();
    let (board, ranges) = match fields.as_slice() {
        [] => (
            "",
            &["22+,A2s+,KTs+,AQo+", "55+,AT+,KQs:0.5", "88+,AJs+,AKo"][..],
        ),
        [board, ranges @ ..] => (*board, ranges),
    };
    let Some(r) = calculate(board, ranges, Options::default(), &AtomicBool::new(false))? else {
        return Err("Cancelled.".into());
    };
    let stop = match r.stopped {
        Stop::Samples => "Sample target reached",
        Stop::ProposalLimit => "Proposal limit reached before the sample target",
    };
    println!("Sampled equity   Seed {}   {stop}", r.seed);
    println!(
        "Accepted {} of {} requested   Proposals {} of {}   Collisions {}",
        r.accepted,
        r.requested,
        r.proposals(),
        r.max_proposals,
        r.collisions
    );
    for (i, p) in r.players.iter().enumerate() {
        println!(
            "Seat {}   {}   Equity {:.2}%   Win {:.2}%   Tie {:.2}%   Loss {:.2}%",
            i + 1,
            ranges[i],
            100. * p.equity(),
            100. * p.win,
            100. * p.tie,
            100. * p.loss
        );
    }
    println!(
        "95% error bound for each seat separately   ±{:.2} percentage points",
        (10_000. * r.margin_95()).ceil() / 100.
    );
    Ok(())
}
