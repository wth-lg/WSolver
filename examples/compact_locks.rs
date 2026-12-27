//! Run `cargo run --locked --release --example compact_locks`.
use chop_solver::spot::Lock;
use wsolver::{
    DEMO, from_json,
    navigation::Tree,
    postflop::{sharing::Mode, update::Schedule},
};

fn main() -> Result<(), String> {
    println!("Queens facing a 10 bb bet into 10 bb. Gap measures only permitted deviations.");
    for (label, checks) in [
        ("Free play", None),
        ("No bluffs", Some("3d3s")),
        ("No value bets", Some("KhKs")),
    ] {
        let mut spot = from_json::<wsolver::Spot>(DEMO.as_bytes())?;
        if let Some(hand) = checks {
            spot.locks.push(Lock {
                line: vec![],
                hands: Some(hand.into()),
                strategy: [("check".into(), 1.)].into(),
            });
        }
        let solved = Tree::new(spot)?.solve_compact(
            Schedule::Stock,
            Mode::Physical,
            &false.into(),
            |_| {},
        )?;
        let facing = solved.tree().decision(&["bet:10"])?;
        let call = facing.choice("call")?.column;
        let queens = &solved.solution().nodes[facing.index].combos[0];
        println!(
            "{label:14} call {:6.2}%   call EV {:+.4} bb   gap {:.5}%   {:?}",
            queens.strategy[call] * 100.,
            queens.ev[call].ok_or("No bet reaches queens")?,
            solved.solution().exploitability_pct,
            solved.solution().stopped,
        );
    }
    Ok(())
}
