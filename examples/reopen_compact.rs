//! Run `cargo run --release --locked --example reopen_compact`.
//! Keep the input spot, schedule and sharing choice alongside the returned bytes.
use chop_solver::cards::parse_card;
use std::time::Instant;
use wsolver::{
    Spot,
    navigation::Tree,
    postflop::{sharing::Mode, update::Schedule},
};

fn main() -> Result<(), String> {
    let mut spot: Spot = wsolver::from_json(include_bytes!("turn.json"))?;
    spot.board = "Qs 9s 4s 2s".into();
    let mode = Mode::Suits;
    for schedule in [Schedule::Stock, Schedule::Hs15] {
        let start = Instant::now();
        let solved =
            Tree::new(spot.clone())?.solve_compact(schedule, mode, &false.into(), |_| {})?;
        let solve = start.elapsed();
        let bytes = solved.compact_snapshot()?;
        drop(solved);

        let start = Instant::now();
        let reopened = Tree::new(spot.clone())?.restore_compact(&bytes, schedule, mode)?;
        let restore = start.elapsed();
        assert_eq!(reopened.compact_snapshot()?, bytes);
        let report = reopened.solution();
        let ip = reopened.tree().decision(&["check"])?;
        let river = reopened.next_spot(&["check", "check"], parse_card("6c")?)?;
        println!(
            "{schedule:?}  {:?}  gap {:.5}%  {} bytes  solve {solve:?}  restore {restore:?}",
            report.stopped,
            report.exploitability_pct,
            bytes.len()
        );
        let response = reopened
            .distribution(ip.index)?
            .ok_or("check was never played")?;
        for action in response.actions {
            println!(
                "After a check, IP plays {} {:.2}% of the time.",
                action.choice.key,
                100. * action.probability
            );
        }
        println!(
            "After two checks the next setup is {} with pot {}.",
            river.board, river.pot
        );
    }
    Ok(())
}
