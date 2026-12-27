//! Run `cargo run --release --locked --example compact_solve`.
use std::sync::atomic::AtomicBool;
use wsolver::{
    from_json,
    postflop::{Trainer, update::Schedule},
};

fn main() -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    for input in [include_str!("flop.json"), include_str!("river.json")] {
        for schedule in [Schedule::Stock, Schedule::Hs15, Schedule::Hs30] {
            let result = Trainer::new(from_json(input.as_bytes())?, &cancel)?.run(
                schedule,
                &cancel,
                |_| {},
            )?;
            let tree = result.layout.tree();
            let p = result.progress;
            println!(
                "{} {schedule:?} {:?} in {} rounds ({:.4}s, {} bytes) EV {:.5?} gains {:.6?} gap {:.6}%",
                tree.spot().board,
                result.stopped,
                p.iterations,
                p.seconds,
                result.estimated_bytes,
                p.ev,
                p.gain,
                p.exploitability_pct
            );
            let hands = result.layout.ranges()[0];
            for (i, hand) in hands.iter().enumerate() {
                let [a, b] = hand.cards.map(chop_solver::cards::card_name);
                print!("  {a}{b}");
                for c in &tree.decisions()[0].choices {
                    print!(
                        "  {} {:.2}%",
                        c.key,
                        result.root_policy[c.column * hands.len() + i] * 100.
                    );
                }
                println!();
            }
        }
    }
    Ok(())
}
