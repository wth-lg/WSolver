//! Run `cargo run --release --locked --example prize_streets`.
//! The selected boards affect play from the blinds. Only these seats compete.
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Game, Menu,
    deals::streets::exact,
    streets::{Postflop, Tree},
    train::{PrizeOptions, Stop, streets::Plan},
};

fn main() -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    let size = |chips| {
        vec![Menu {
            to: vec![chips],
            all_in: false,
        }]
    };
    let game = Game {
        stacks: vec![10, 16, 22],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: size(4),
        allow_limps: true,
    };
    let post = Postflop {
        flop: size(2),
        turn: size(2),
        river: size(2),
    };
    let tree = Tree::new(&game, &post, 5000)?;
    let boards = [
        ("2c3d4h7s8s", 1.),
        ("2c3d4h7sKd", 2.),
        ("2c3d4h7sKc", 1.),
        ("2c3d4h7s9d", 2.),
        ("2c3d4h7sQh", 1.),
    ];
    let deals = exact(&["AcAh", "KcKs,QdQs:0.5", "9s9c"], &boards, 3, &cancel)?.unwrap();
    let plan = Plan::new(&tree, &deals, 3, 32, &cancel)?.unwrap();
    let options = PrizeOptions {
        threads: 3,
        max_iterations: 256,
        target_prize: Some(0.001),
        max_memory_mb: 32,
    };
    let prizes = plan.solve_prizes(&[60., 40.], options, &cancel)?.unwrap();
    let report = &prizes.changes;
    let reason = match report.stopped {
        Stop::Target => "Target met",
        Stop::Iterations => "Round limit",
        Stop::Terminal => "Forced finish",
    };
    println!(
        "60 / 40 / 0 payouts · {reason} after {} rounds",
        report.iterations
    );
    println!(
        "Mean gain {:.5} prize units · target {}",
        report.mean_gain,
        prizes.target_prize.unwrap()
    );
    for (i, seat) in report.seats.iter().enumerate() {
        println!(
            "Seat {} starts at {:.3}, change {:+.3}, gain {:.5}",
            i + 1,
            prizes.baseline[i],
            seat.ev,
            seat.gain
        );
    }
    // The button has one hand. Both the opponents and the river are hidden.
    let row = plan.rows(tree.root().index()).unwrap().next().unwrap();
    let hand = report.row(row.index).unwrap();
    println!("Button AcAh · change from before blinds in prize units");
    for (i, (action, _)) in tree.root().choices().enumerate() {
        println!(
            "{action:?}  {:.4}%  {:+.3}",
            100. * hand.strategy[i],
            hand.action_ev.unwrap()[i]
        );
    }
    println!("Gain measures a unilateral improvement. Small gains do not guarantee equilibrium.");
    Ok(())
}
