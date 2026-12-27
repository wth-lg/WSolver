//! Run `cargo run --release --locked --example compact_study`.
use chop_solver::cards::parse_card;
use std::sync::atomic::AtomicBool;
use wsolver::{
    from_json,
    navigation::Tree,
    postflop::{sharing::Mode, update::Schedule},
};

fn main() -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    let study =
        |spot| Tree::new(spot)?.solve_compact(Schedule::Stock, Mode::Suits, &cancel, |_| {});
    let solved = study(from_json(include_bytes!("river.json"))?)?;
    let facing = solved.tree().decision(&["bet:10"])?;
    let queens = &solved.solution().nodes[facing.index].combos[0];
    let call = facing.choice("call")?.column;
    println!(
        "{} facing 10, call {:.2}% with EV {:+.5} chips",
        queens.cards,
        100. * queens.strategy[call],
        queens.ev[call].ok_or("No compatible opponent reaches this bet")?
    );

    // A separate turn example. Re-solving the reached ranges is a fresh game.
    let turn = study(from_json(include_bytes!("turn.json"))?)?;
    let river = study(turn.next_spot(&["check", "check"], parse_card("6s")?)?)?;
    let spot = river.tree().spot();
    println!(
        "After two checks, {} with pot {} and stack {}. Fresh river solve stopped at {:?} with gap {:.5}%.",
        spot.board,
        spot.pot,
        spot.stack,
        river.solution().stopped,
        river.solution().exploitability_pct
    );
    Ok(())
}
