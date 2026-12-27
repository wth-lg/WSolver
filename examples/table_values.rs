//! Run `cargo run --release --locked --example table_values`.
use std::sync::atomic::AtomicBool;
use wsolver::table::{Action::*, Game, Menu, Tree, deals};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = Game {
        stacks: vec![5, 10, 15],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![
            Menu {
                to: vec![],
                all_in: true
            };
            2
        ],
        allow_limps: true,
    };
    let tree = Tree::new(&game, 1_000)?;
    let facing = tree.replay(&[(0, RaiseTo(5)), (1, Call), (2, RaiseTo(15))])?;
    let ends = [facing.play(1, Call)?, facing.play(1, Fold)?];
    let hands = ["AcAh", "KcKs", "QdQs"];
    let table = deals::exact(&hands, 4, &AtomicBool::new(false))?.unwrap();
    let mut net = [[0.; 3]; 2];
    for deal in table.deals() {
        for order in deal.outcomes {
            let p = deal.probability * f64::from(order.boards) / f64::from(table.boards_per_deal);
            for (ev, node) in net.iter_mut().zip(ends) {
                let result = node.settle(order.ranks())?;
                for (v, chips) in ev.iter_mut().zip(result.net) {
                    *v += p * chips as f64;
                }
            }
        }
    }
    println!(
        "{hands:?}, {} boards, {} finish orders",
        table.boards_per_deal,
        table.outcome_count()
    );
    println!(
        "Net ticks after the short call (5 returned to seat 3)  {:.6?}",
        net[0]
    );
    println!(
        "Net ticks after folding KcKs (both cards still out)  {:.6?}",
        net[1]
    );
    Ok(())
}
