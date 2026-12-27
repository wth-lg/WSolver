//! Run `cargo run --release --locked --example play_hand`.
use chop_solver::cards::card_name;
use std::sync::Arc;
use wsolver::{
    navigation::Tree,
    play::{Hand, Phase},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Fix the lead and raise. The solver evaluates the reply.
    let spot = wsolver::from_json(
        br#"{
        "board":"Qs 9h 4d 2c", "pot":10, "stack":40,
        "oop_range":"AsAd:0.5,8d8h", "ip_range":"AhAc",
        "turn":{"bet":[50],"raise":[50],"allin":false}, "raise_cap":1,
        "river":{"bet":[],"allin":false},
        "target_exploitability":1,"max_iterations":20,
        "locks":[
            {"line":[],"strategy":{"bet:5":1}},
            {"line":["bet:5"],"strategy":{"raise:15":1}}
        ]
    }"#,
    )?;
    let solved = Arc::new(Tree::new(spot)?.solve()?);
    let index = solved.tree().decision(&["bet:5", "raise:15"])?.index;
    let mut hand = Hand::new(solved, index, 1)?;
    loop {
        let v = hand.view();
        match v.phase {
            Phase::Hero => {
                let key = if v.price > 0. { "call" } else { "check" };
                println!(
                    "You hold {} on {}. Pot {}. Price {}.",
                    v.cards.map(card_name).concat(),
                    v.board
                        .iter()
                        .copied()
                        .map(card_name)
                        .collect::<Vec<_>>()
                        .join(" "),
                    v.pot,
                    v.price
                );
                let grade = hand.choose(key)?;
                println!("You {key}. Model EV loss {:.3} chips.", grade.loss);
            }
            Phase::Opponent => {
                hand.advance()?;
                println!(
                    "Opponent plays {}.",
                    hand.view().history.last().unwrap().key
                );
            }
            Phase::NextStreet => {
                println!("Solving a fresh river game with the reached ranges.");
                hand.advance()?;
            }
            Phase::Showdown { opponent, outcome } => {
                println!(
                    "Opponent held {}. Sampled result {outcome:?}.",
                    opponent.map(card_name).concat()
                );
                break;
            }
            Phase::Fold { folder } => {
                println!("Seat {folder} folded.");
                break;
            }
            Phase::Stopped(reason) => return Err(reason.into()),
        }
    }
    Ok(())
}
