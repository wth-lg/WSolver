//! Run `cargo run --release --locked --example table_streets`.
use wsolver::table::{
    Action::*,
    Game, Menu,
    streets::{Postflop, Tree},
};

fn main() -> Result<(), &'static str> {
    let size = |to| Menu {
        to: vec![to],
        all_in: false,
    };
    let game = Game {
        stacks: vec![25, 35, 45],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 1,
        raises: vec![size(5)],
        allow_limps: true,
    };
    let post = Postflop {
        flop: vec![size(4), size(11)],
        turn: vec![size(6)],
        river: vec![Menu {
            to: vec![],
            all_in: true,
        }],
    };
    let tree = Tree::new(&game, &post, 50_000)?;
    println!("{} betting nodes for all runouts", tree.node_count());
    let mut node = tree.root();
    for (seat, action) in [
        (0, RaiseTo(5)),
        (1, Call),
        (2, Call),
        (1, Check),
        (2, RaiseTo(4)),
        (0, Call),
        (1, RaiseTo(11)),
        (2, Call),
        (0, Call),
        (1, Check),
        (2, Check),
        (0, Check),
        (1, Check),
        (2, Check),
        (0, RaiseTo(8)),
        (1, Call),
        (2, Fold),
    ] {
        let choices: Vec<_> = node.choices().map(|(choice, _)| choice).collect();
        println!(
            "#{} {:?} ({} board cards)  bets {:?}  paid {:?}  seat {seat} {choices:?} -> {action:?}",
            node.index(),
            node.street(),
            node.board_len(),
            node.bets(),
            node.committed(),
        );
        node = node.play(seat, action)?;
    }
    // Seat 2 folded. Seats 0 and 1 tie. The first odd tick goes left of the button.
    let result = node.settle(&[1, 1, 3])?;
    assert_eq!(&result.net[..3], &[8, 9, -17]);
    println!(
        "Final contributions {:?}, net ticks {:?}",
        node.committed(),
        &result.net[..3]
    );
    Ok(())
}
