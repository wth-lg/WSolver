//! Compare the same cash river with and without a fee.
//! Run `cargo run --release --locked --example raked_river`.

use std::sync::atomic::AtomicBool;
use wsolver::{
    DEMO, Spot, from_json,
    river::{Rake, RakedOutcome, Schedule, Trainer},
};

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(DEMO.as_bytes())?;
    // OOP can bet the pot or check through. IP can only fold or call a bet.
    let mut check = spot.river.clone();
    check.bet.clear();
    spot.river_ip = Some(check);
    println!("{}  |  gross pot {} bb  |  OOP vs IP", spot.board, spot.pot);
    println!(
        "Stop at mean unilateral gain <= {}% of gross pot.",
        spot.target_exploitability
    );
    println!("Variable rake is general-sum. DCFR may miss the target.");
    println!("Small differences can reflect f32 reach and payoff rounding.");
    let mut trainer = Trainer::new(spot)?;
    let seats = ["OOP", "IP"];
    for (label, rake) in [
        ("No rake", Rake::default()),
        ("5% rake capped at 1 bb", Rake::new(5., Some(1.))?),
    ] {
        let RakedOutcome::Finished {
            progress: p,
            stopped,
            nodes,
            ..
        } = trainer.run_raked(rake, Schedule::Stock, &AtomicBool::new(false), |_| {})?
        else {
            return Err("cancelled".into());
        };
        println!(
            "\n{label}  |  {stopped:?} at {} rounds  |  mean gain {:.6}%",
            p.iterations, p.mean_gain_pct
        );
        for (seat, name) in seats.iter().enumerate() {
            println!(
                "{name}  average {:.6} bb  best response {:.6} bb  gain {:.6} bb",
                p.ev[seat], p.best_response_ev[seat], p.gain[seat]
            );
        }
        println!(
            "Expected rake {:.6} bb  |  balance residual {:+.2e} bb",
            p.expected_rake, p.balance_residual
        );
        for (d, node) in trainer.tree().decisions().iter().zip(nodes) {
            if d.choices.len() == 1 {
                continue;
            }
            for hand in node.combos {
                print!("{:3}  {}", seats[d.player], hand.cards);
                for c in &d.choices {
                    if let Some(ev) = hand.ev[c.column] {
                        print!(
                            "  |  {} {:.2}%  EV {:+.5} bb",
                            c.key,
                            100. * hand.strategy[c.column],
                            ev
                        );
                    }
                }
                println!();
            }
        }
    }
    Ok(())
}
