//! Run `cargo run --release --locked --example table_study`.
use chop_solver::{cards::card_name, equity::combo_cards};
use std::sync::atomic::AtomicBool;
use wsolver::table::{Game, Menu, Tree, deals, train};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let shove = Menu {
        to: vec![],
        all_in: true,
    };
    let tree = Tree::new(
        &Game {
            stacks: vec![10, 10],
            button: 0,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: vec![shove],
            allow_limps: false,
        },
        32,
    )?;
    let cancel = AtomicBool::new(false);
    let deals = deals::exact(&["AcAh,7c2d", "KcKs"], 2, &cancel)?.unwrap();
    let options = train::Options {
        max_iterations: 20_000,
        target_ticks: Some(0.001),
        ..Default::default()
    };
    let report = train::solve(&tree, &deals, options, &cancel)?.unwrap();
    println!(
        "Shove or fold, no further betting. {:?} after {} rounds, mean gain {:.7} ticks",
        report.stopped, report.iterations, report.mean_gain
    );
    for (i, s) in report.seats.iter().enumerate() {
        println!(
            "Seat {i} net {:+.6}, best response {:+.6}, gain {:.7}",
            s.ev, s.best_response_ev, s.gain
        );
    }
    for d in report.decisions {
        println!("Node {} seat {} {:?}", d.node, d.actor, d.actions);
        for h in d.hands {
            let [a, b] = combo_cards(h.combo as usize).map(card_name);
            let ev = h
                .action_ev
                .as_deref()
                .expect("both actions have initial reach");
            println!(
                "{a}{b} joint reach {:.5}, frequencies {:.5?}, net ticks {ev:.5?}",
                h.reach(),
                h.strategy
            );
        }
    }
    Ok(())
}
