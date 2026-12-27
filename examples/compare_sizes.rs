//! Run `cargo run --release --locked --example compare_sizes`.
use std::sync::atomic::AtomicBool;
use wsolver::{
    DEMO, Spot, from_json,
    navigation::Kind,
    reports::sizes::{Options, Seat, Verdict, compare},
};

fn main() -> Result<(), String> {
    let spot: Spot = from_json(DEMO.as_bytes())?;
    let options = Options::default();
    let report = compare(
        &spot,
        Seat::Oop,
        &[50., 150., 285., 300.],
        options,
        &AtomicBool::new(false),
        |_, _| {},
    )?;
    println!(
        "River {} · pot {} · stack {} chips",
        spot.board, spot.pot, spot.stack
    );
    println!(
        "OOP holds {} against IP’s {}. Both adapt to each menu.",
        spot.oop_range, spot.ip_range
    );
    println!(
        "A bet reaching {}% of the stack becomes an all-in.",
        100. * spot.allin_threshold
    );
    println!("Each interval estimates OOP value at the start of the river in chips.");
    println!(
        "The low end is the pot minus IP’s best response. The high end is OOP’s best response."
    );
    for (id, row) in report.rows.iter().enumerate() {
        let name = row
            .percent
            .map_or("Current".into(), |p| format!("{p}% pot"));
        print!("\n{id}  {name}  ");
        for choice in &row.choices {
            match choice.kind {
                Kind::Check => print!("Check  "),
                Kind::Bet => print!("Bet {}  ", choice.amount),
                Kind::AllIn => print!("All-in {}  ", choice.amount),
                _ => unreachable!("opening choices only"),
            }
        }
        if let Some(i) = row.same_as {
            println!("Same legal choices as row {i}. Reused its result.");
            continue;
        }
        match &row.result {
            Ok(m) => {
                let p = m.progress;
                println!(
                    "OOP [{:.5}, {:.5}]  {:?} after {} rounds",
                    m.lower, m.upper, m.stopped, p.iterations
                );
                println!(
                    "   EV (OOP, IP) {:.5?}  best responses {:.5?}  gap {:.5}% of pot",
                    p.ev, p.best_response_ev, p.exploitability_pct
                );
                println!(
                    "   {} nodes  {} estimated trainer bytes  {:.4}s to checkpoint",
                    m.physical_nodes, m.estimated_bytes, p.seconds
                );
            }
            Err(e) => println!("Unavailable  {e:?}"),
        }
    }
    println!(
        "\nNumerical margin {:.5} chips. These f32 estimates apply only to the tested menus.",
        report.tolerance
    );
    match report.verdict {
        Verdict::Separated(i) => {
            println!("Row {i} clears every other distinct menu by more than the margin.")
        }
        Verdict::Overlap => println!("The intervals are too close to pick one menu."),
        Verdict::Equivalent => println!("All requests give the same legal choices."),
        Verdict::Incomplete => println!("Some runs failed or missed the target. No preference."),
    }
    Ok(())
}
