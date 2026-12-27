//! Run `cargo run --release --locked --example street_deals`.
use chop_solver::{cards::parse_card, equity::combo_index};
use std::{collections::BTreeSet, sync::atomic::AtomicBool};
use wsolver::table::deals::streets::{self, Street::*};

fn main() -> Result<(), String> {
    let ranges = ["AcAh", "KcKs,QcQs:0.5"];
    // Kc on the river blocks the kings. The last two boards share the
    // same flop as the first, but only the second shares its turn.
    let boards = [("2h3h4h5hKc", 1.), ("4h3h2h5h7h", 2.), ("2h3h4h6h7h", 1.)];
    let flops = [("2h3h4h", 1.)];
    let kk = combo_index(parse_card("Kc")?, parse_card("Ks")?) as u16;
    let cancel = AtomicBool::new(false);
    for (name, prior) in [
        ("Selected runouts", boards.as_slice()),
        ("Every continuation", flops.as_slice()),
    ] {
        let budget = streets::estimate(&ranges, prior)?;
        let Some(rows) = streets::exact(&ranges, prior, 2, &cancel)? else {
            return Ok(());
        };
        let keys = [Preflop, Flop, Turn, River].map(|s| {
            rows.iter()
                .map(|row| row.key(0, s).unwrap())
                .collect::<BTreeSet<_>>()
                .len()
        });
        let kings = rows
            .iter()
            .filter(|r| r.combos()[1] == kk)
            .map(|r| r.probability)
            .sum::<f64>();
        println!(
            "{name}  {} legal of {} candidates",
            rows.len(),
            budget.candidates
        );
        println!("  AcAh keys (preflop, flop, turn, river)  {keys:?}");
        println!("  Probability of KcKs  {kings:.6}");
    }
    Ok(())
}
