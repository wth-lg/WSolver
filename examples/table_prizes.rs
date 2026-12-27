//! Run `cargo run --locked --release --example table_prizes`.
//! Three fixed hands, two places paid. Betting ends preflop. The small
//! blind's cards stay out of the deck even after folding. Multiplayer
//! deviation gains describe this profile and do not certify equilibrium.

use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Action::{Fold, RaiseTo},
    Game, Menu, Tree, deals, train,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cancel = AtomicBool::new(false);
    let tree = Tree::new(
        &Game {
            stacks: vec![10; 3],
            button: 0,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: vec![Menu {
                to: vec![],
                all_in: true,
            }],
            allow_limps: false,
        },
        32,
    )?;
    let deals = deals::exact(&["6h6c", "7c2d", "AsKd"], 4, &cancel)?.unwrap();
    let chips = train::solve(
        &tree,
        &deals,
        train::Options {
            target_ticks: None,
            ..Default::default()
        },
        &cancel,
    )?
    .unwrap();
    let prizes = train::solve_prizes(
        &tree,
        &deals,
        &[60., 40.],
        train::PrizeOptions::default(),
        &cancel,
    )?
    .unwrap();

    let node = tree.replay(&[(0, RaiseTo(10)), (1, Fold)])?;
    let combo = deals.deals().next().unwrap().combos[2];
    println!("10 ticks each, blinds 1/2, prizes 60/40/0. Betting ends preflop.");
    println!("6h6c shoves, 7c2d folds. AsKd in the big blind faces 8 more.");
    for (unit, report) in [("ticks", &chips), ("prize units", &prizes.changes)] {
        let hand = report.hand(node.index(), combo).unwrap();
        let ev = hand.action_ev.as_ref().unwrap();
        println!(
            "Net change in {unit} for fold {:+.4}, for call {:+.4}. Call frequency {:.2}% after {} rounds.",
            ev[0],
            ev[1],
            hand.strategy[1] * 100.,
            report.iterations
        );
    }
    println!(
        "Prize units by seat, mean gain {:.3e}",
        prizes.changes.mean_gain
    );
    for (i, seat) in prizes.changes.seats.iter().enumerate() {
        println!(
            "Seat {i} starts at {:.4}, change {:+.4}, gain from deviating {:.3e}",
            prizes.baseline[i], seat.ev, seat.gain
        );
    }
    Ok(())
}
