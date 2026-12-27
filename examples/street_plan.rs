//! Run `cargo run --release --locked --example street_plan`.
use chop_solver::cards::card_name;
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Action::*,
    Game, Menu,
    deals::streets::exact,
    streets::{Postflop, Tree},
    train::streets::Plan,
};

fn main() -> Result<(), String> {
    let game = Game {
        stacks: vec![10, 16, 22],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![],
        allow_limps: true,
    };
    let bets = vec![Menu {
        to: vec![2],
        all_in: false,
    }];
    let post = Postflop {
        flop: bets.clone(),
        turn: bets.clone(),
        river: bets,
    };
    let tree = Tree::new(&game, &post, 50_000)?;
    let cancel = AtomicBool::new(false);
    // The Kc river rules out KcKs. Seat 0 still has just one turn decision.
    let boards = [("2c3d4h7s8s", 1.), ("2c3d4h7sKd", 2.), ("2c3d4h7sKc", 1.)];
    let deals = exact(&["AcAh", "KcKs,QdQs:0.5", "9s9c"], &boards, 2, &cancel)?.unwrap();
    let plan = Plan::new(&tree, &deals, 2, 32, &cancel)?.unwrap();
    println!(
        "{} scenarios for {} nodes\n{:?}",
        deals.len(),
        tree.node_count(),
        plan.stats()
    );

    let mut node = tree.replay(&[(0, Call), (1, Call), (2, Check)])?;
    while node.actor().is_some() {
        node = node.play(1, Check)?.play(2, Check)?;
        for row in plan.rows(node.index()).unwrap() {
            let public = row
                .key
                .board()
                .iter()
                .copied()
                .map(card_name)
                .collect::<String>();
            println!(
                "AcAh on {public}  row {}  cells {:?}  scenarios {:?}",
                row.index, row.cells, row.scenarios
            );
        }
        node = node.play(0, Check)?;
    }
    for (i, deal) in deals.iter().enumerate() {
        println!(
            "Scenario {i}  mass {:.3}  check-down ticks {:?}",
            deal.probability,
            plan.net(node.index(), i).unwrap()
        );
    }
    Ok(())
}
