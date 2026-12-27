//! Run `cargo run --release --locked --example train_streets`.
//! These selected boards condition the entire game, including preflop.
use chop_solver::cards::card_name;
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Action::{Call, Check, RaiseTo},
    Game, Menu,
    deals::streets::exact,
    streets::{Postflop, Street, Tree},
    train::{Options, streets::Plan},
};

fn main() -> Result<(), String> {
    let game = Game {
        stacks: vec![10, 16, 22],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![Menu {
            to: vec![4],
            all_in: false,
        }],
        allow_limps: true,
    };
    let bet = vec![Menu {
        to: vec![2],
        all_in: false,
    }];
    let post = Postflop {
        flop: bet.clone(),
        turn: bet.clone(),
        river: bet,
    };
    let tree = Tree::new(&game, &post, 50_000)?;
    // One turn row for aces. The Kc river excludes KcKs.
    let boards = [
        ("2c3d4h7s8s", 1.),
        ("2c3d4h7sKd", 2.),
        ("2c3d4h7sKc", 1.),
        ("2c3d4h7s9d", 2.),
        ("2c3d4h7sQh", 1.),
    ];
    let cancel = AtomicBool::new(false);
    let deals = exact(&["AcAh", "KcKs,QdQs:0.5", "9s9c"], &boards, 3, &cancel)?.unwrap();
    let plan = Plan::new(&tree, &deals, 3, 32, &cancel)?.unwrap();
    let options = Options {
        max_iterations: 256,
        ..Options::default()
    };
    let report = plan.solve(options, &cancel)?.unwrap();
    println!(
        "{} scenarios, {} rounds ({:?}), mean gain {:.5} ticks",
        deals.len(),
        report.iterations,
        report.stopped,
        report.mean_gain
    );
    for (seat, v) in report.seats.iter().enumerate() {
        println!(
            "Seat {seat}  net {:+.4}  best response {:+.4}  gain {:.4}",
            v.ev, v.best_response_ev, v.gain
        );
    }
    // Follow a raise and two calls, then checks. Inspect only the button's visible cards.
    let mut node = tree.root();
    while node.actor().is_some() {
        for row in plan.rows(node.index()).unwrap() {
            let hand = report.row(row.index).unwrap();
            let board: String = row.key.board().iter().copied().map(card_name).collect();
            println!(
                "{:?} AcAh {board}  reach {:.3e}",
                node.street(),
                hand.reach()
            );
            for (a, (action, _)) in node.choices().enumerate() {
                let value = hand
                    .action_ev
                    .map_or_else(|| "unavailable".into(), |ev| format!("{:+.3} ticks", ev[a]));
                println!("  {action:?}  {:.2}%  {value}", 100. * hand.strategy[a]);
            }
        }
        node = if node.street() == Street::Preflop {
            tree.replay(&[(0, RaiseTo(4)), (1, Call), (2, Call)])?
        } else {
            node.play(0, Check)?
        };
        if node.actor().is_some() {
            node = node.play(1, Check)?.play(2, Check)?;
        }
    }
    Ok(())
}
