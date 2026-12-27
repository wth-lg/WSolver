//! Run `cargo run --release --locked --example compact_reports`.
use std::sync::atomic::AtomicBool;
use wsolver::{
    from_json,
    postflop::{Trainer, update::Schedule},
};

fn main() -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    for (input, bet) in [
        (include_str!("river.json"), "bet:10"),
        (include_str!("flop.json"), "allin"),
    ] {
        let result = Trainer::new(from_json(input.as_bytes())?, &cancel)?.run_with_reports(
            Schedule::Stock,
            &cancel,
            |_| {},
        )?;
        let tree = result.outcome.layout.tree();
        let decision = tree.decision(&[bet])?;
        let node = &result.nodes[decision.index];
        let progress = result.outcome.progress;
        println!(
            "{} facing {bet} after {} rounds ({:?}, gap {:.5}%)",
            tree.spot().board,
            progress.iterations,
            result.outcome.stopped,
            progress.exploitability_pct
        );
        for hand in &node.combos {
            println!("  IP {} reach {:.4}", hand.cards, hand.reach);
            for c in &decision.choices {
                let ev = hand.ev[c.column]
                    .map_or_else(|| "unavailable".into(), |v| format!("{v:+.5} chips"));
                println!(
                    "    {} {:.2}%  EV {ev}",
                    c.key,
                    100. * hand.strategy[c.column]
                );
            }
        }
    }
    Ok(())
}
