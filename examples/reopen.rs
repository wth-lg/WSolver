//! Run `cargo run --release --locked --example reopen`.
//! The caller keeps the input spot alongside these bytes. No files are written.

use std::time::Instant;
use wsolver::{Spot, navigation::Tree};

fn main() -> Result<(), String> {
    let river = wsolver::from_json(wsolver::DEMO.as_bytes())?;
    let turn: Spot = wsolver::from_json(include_bytes!("turn.json"))?;
    let mut broad = turn.clone();
    broad.oop_range = "22+,A2+,K5+,Q7+,J8+,T8+,98,87s,76s".into();
    broad.ip_range = "44+,A7+,A2s+,K9+,K5s+,Q9+,Q6s+,J9+,T8+,97s+,86s+".into();
    broad.storage = chop_solver::cells::Storage::I16;
    broad.isomorphism = false;
    broad.max_iterations = 1;
    broad.target_exploitability = 0.0;

    for (name, spot) in [("river", river), ("turn", turn), ("broad turn", broad)] {
        let start = Instant::now();
        let solved = Tree::new(spot.clone())?.solve()?;
        let solve = start.elapsed();
        let bytes = solved.snapshot()?;
        let start = Instant::now();
        let reopened = Tree::new(spot)?.restore(&bytes)?;
        let reload = start.elapsed();

        let fields = |s: &wsolver::navigation::Solved| {
            serde_json::to_vec(&(s.estimate(), s.solution())).unwrap()
        };
        assert_eq!(fields(&solved), fields(&reopened));
        assert_eq!(bytes, reopened.snapshot()?);
        let report = reopened.solution();
        println!(
            "{name}  {:?} after {} iterations  {} bytes  solve {solve:?}  reopen {reload:?}",
            report.stopped,
            report.iterations,
            bytes.len()
        );
    }
    Ok(())
}
