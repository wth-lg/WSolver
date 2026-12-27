//! Run `cargo run --release --locked --example pot_limit`.
//! This PLO4 hand tracks only the betting. A separate evaluator would
//! compare the best two private cards plus three board cards for each seat.

use std::cmp::Ordering;
use wsolver::pot_limit::{Action::*, Game, Menu, Round, Street, Tree};

fn main() -> Result<(), &'static str> {
    let pot = Menu {
        percent: vec![100],
        all_in: false,
    };
    let half = Menu {
        percent: vec![50],
        all_in: false,
    };
    let shove = Menu {
        percent: vec![],
        all_in: true,
    };
    let game = Game {
        start: Street::Flop,
        pot: 10,
        stacks: [100, 100],
        min_bet: 2,
        flop: Round {
            open: [pot.clone(), pot.clone()],
            raise: [pot.clone(), pot],
            max_raises: 1,
        },
        turn: Round {
            open: [half.clone(), half],
            ..Round::default()
        },
        river: Round {
            open: [Menu::default(), shove],
            ..Round::default()
        },
    };
    let tree = Tree::new(&game, 512)?;
    let mut node = tree.root();
    println!(
        "PLO4 high · {} betting prefixes · amounts in ticks",
        tree.node_count()
    );
    for (seat, action) in [
        (0, Bet(10)),
        (1, RaiseTo(40)), // Match 10, then raise by the new pot of 30.
        (0, Call(30)),
        (0, Bet(45)),
        (1, Call(45)),
        (0, Check),
        (1, Bet(15)),
    ] {
        let child = node.play(seat, action)?;
        println!(
            "{:?} ({} cards)  {} {action:?}  pot {}  behind {:?}",
            node.street(),
            node.board_len(),
            ["OOP", "IP"][seat],
            child.pot(),
            child.behind()
        );
        node = child;
    }
    let call = node.play(0, Call(15))?;
    println!(
        "River fold  net OOP, IP {:?}",
        node.play(0, Fold)?.net(Ordering::Equal)?
    );
    println!(
        "River call  paid {:?}  final pot {}",
        call.committed(),
        call.pot()
    );
    for result in [Ordering::Greater, Ordering::Equal, Ordering::Less] {
        println!("OOP rank {result:?} vs IP  net {:?}", call.net(result)?);
    }
    Ok(())
}
