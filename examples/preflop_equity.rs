//! Run `cargo run --release --locked --example preflop_equity` for aces vs kings.
//! Append `-- 'AsAh,KhKd:0.5' 'AdAc,KhKs' 2` for custom ranges and threads.
use chop_solver::equity::BOARDS;
use wsolver::equity::preflop;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (ranges, threads) = match args.as_slice() {
        [] => (["AsAh", "KdKc"], 2),
        [a, b, rest @ ..] if rest.len() <= 1 => {
            let threads = rest
                .first()
                .map_or(Ok(2), |s| s.parse())
                .map_err(|_| "invalid thread count")?;
            ([a.as_str(), b.as_str()], threads)
        }
        _ => return Err("usage: preflop_equity [RANGE1 RANGE2 [THREADS]]".into()),
    };
    let report = preflop::calculate(ranges, threads)?;
    println!(
        "Legal matchups {}  total weight {}  boards per matchup {BOARDS}  new evaluations {}",
        report.pairs, report.deal_mass, report.equity.evaluations
    );
    for (i, player) in report.equity.players.iter().enumerate() {
        let p = player.overall;
        println!(
            "Seat {}  live classes {}  combos {}  win {:.6}%  tie {:.6}%  loss {:.6}%  equity {:.6}%",
            i + 1,
            player.classes.len(),
            player.combos.len(),
            p.win * 100.,
            p.tie * 100.,
            p.loss * 100.,
            p.equity() * 100.
        );
    }
    Ok(())
}
