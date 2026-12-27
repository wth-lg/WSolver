//! Run `cargo run --release --locked --example shared_layout`.
//! Project storage for a suit-invariant game without allocating learned arrays.
use chop_solver::cards::card_name;
use wsolver::{
    Spot, from_json,
    postflop::{
        Layout, NodeKind,
        sharing::{Mode, Plan},
    },
};

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(include_bytes!("flop.json"))?;
    spot.board = "As8s3s".into();
    spot.oop_range = "TT+,KQs".into();
    spot.ip_range = "99+,QJs".into();
    spot.river.bet.push(50.);
    spot.turn = Some(spot.river.clone());
    let layout = Layout::new(spot)?;
    let plan = Plan::new(&layout, Mode::Suits)?;
    let root = plan.root();
    println!(
        "Both f32 arrays require {} bytes with physical cards or {} bytes with sharing",
        layout.estimate().payload_bytes,
        plan.payload_bytes()
    );
    println!(
        "The planner retains {} additional bytes",
        plan.retained_bytes()
    );

    // The first nonempty chance node follows the flop checks.
    let chance = layout
        .nodes()
        .iter()
        .position(|node| matches!(node.kind, NodeKind::Chance { stride: 1.., .. }))
        .unwrap();
    let turns = root.edges(chance);
    println!("{} representative turns out of 49", turns.len());
    for turn in turns.take(2) {
        let cards = turn.members().map(card_name).collect::<Vec<_>>().join(", ");
        println!(
            "{} represents {cards} at cells {:?} in each chance slice",
            card_name(turn.card),
            turn.span
        );
    }
    Ok(())
}
