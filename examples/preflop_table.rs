//! Run `cargo run --release --locked --example preflop_table`.
use wsolver::table::{Action::*, Game, Menu, Tree};

fn main() -> Result<(), &'static str> {
    let game = Game {
        stacks: vec![5, 10, 15],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![
            Menu {
                to: vec![4],
                all_in: true,
            },
            Menu {
                to: vec![],
                all_in: true,
            },
        ],
        allow_limps: true,
    };
    let tree = Tree::new(&game, 1_000)?;
    let option = tree.replay(&[(0, Call), (1, Call)])?;
    assert_eq!(option.actor(), Some(2));
    let choices: Vec<_> = option.choices().map(|(a, _)| a).collect();
    println!("After two limps the big blind can choose {choices:?}.");
    assert_eq!(option.play(2, Check)?.actor(), None);

    // Button shoves, small blind calls, big blind shoves, small blind calls short.
    let end = tree.replay(&[(0, RaiseTo(5)), (1, Call), (2, RaiseTo(15)), (1, Call)])?;
    let result = end.settle(&[3, 2, 1])?;
    assert_eq!(&result.payouts[..3], &[15, 10, 5]);
    assert_eq!(result.uncalled, Some((2, 5)));
    println!(
        "Bets {:?}, payouts {:?} including 5 returned to the big blind, net {:?}.",
        end.bets(),
        &result.payouts[..3],
        &result.net[..3]
    );
    Ok(())
}
