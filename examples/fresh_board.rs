//! Run `cargo run --release --locked --example fresh_board`.
use std::sync::Arc;
use wsolver::{
    navigation::Tree,
    play::{Hand, fresh},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let original = Tree::new(wsolver::from_json(wsolver::DEMO.as_bytes())?)?.solve()?;
    let facing = original.tree().decision(&["bet:10"])?;
    // The board and actual deal use independent seeds. Play only this draw.
    let (solved, index) = fresh::solve(&original, facing.index, 42)?;
    println!(
        "Study {} → Play hand {}",
        original.tree().spot().board,
        solved.tree().spot().board
    );
    let mut hand = Hand::new(Arc::new(solved), index, 97)?;
    let view = hand.view();
    println!("Pot {}. Price {}.", view.pot, view.price);
    let grade = hand.choose("call")?;
    println!(
        "Call. EV loss {:.5} chips. {:?}",
        grade.loss,
        hand.view().phase
    );
    Ok(())
}
