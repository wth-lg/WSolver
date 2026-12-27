//! Compare a chip transfer with an unchanged payout schedule.
//! Run `cargo run --release --locked --example field_icm`.
use std::sync::atomic::AtomicBool;
use wsolver::icm::field;

fn main() -> Result<(), String> {
    let mut stacks = vec![100.; 512];
    let payouts = [5000., 3000., 2000., 1000., 500.];
    let cancel = AtomicBool::new(false);
    let solve = |chips: &[f64]| {
        field::calculate(chips, &payouts, 4, &cancel)?.ok_or_else(|| String::from("Cancelled"))
    };
    let before = solve(&stacks)?;
    let cost = before.estimate;
    println!(
        "{} · {} players · {} places · {} nodes · {} workers",
        cost.method, cost.players, cost.places, cost.nodes, cost.workers
    );
    // Move 50 chips from the second player to the first.
    stacks[0] += 50.;
    stacks[1] -= 50.;
    let after = solve(&stacks)?;
    for i in 0..2 {
        let start = &before.players[i];
        let end = &after.players[i];
        println!(
            "Seat {} · {:.0} → {:.0} chips · first {:.4}% → {:.4}% · expected prize {:.3} → {:.3} ({:+.3})",
            i + 1,
            start.stack,
            end.stack,
            100. * start.finish[0],
            100. * end.finish[0],
            start.expected_prize,
            end.expected_prize,
            end.expected_prize - start.expected_prize
        );
    }
    println!("These numerical estimates assume equal skill. Actual tournament results can differ.");
    Ok(())
}
