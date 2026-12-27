//! Run `cargo run --release --locked --example postflop_layout`.
//! Compare the template and projected arrays to a native estimate without suit merging.

use chop_solver::tree::{Builder, Deal, NO_CARD, Street};
use std::time::Instant;
use wsolver::{Spot, from_json, postflop::Layout};

fn compare(mut spot: Spot) -> Result<(), String> {
    spot.isomorphism = false;
    let mut times = [0.; 11];
    for t in &mut times {
        let input = spot.clone();
        let start = Instant::now();
        let layout = Layout::new(input)?;
        *t = start.elapsed().as_secs_f64() * 1e6;
        std::hint::black_box(layout);
    }
    times.sort_by(f64::total_cmp);
    let layout = Layout::new(spot)?;
    let size = layout.estimate();
    // Count the two fixed trees with every turn and river, without building
    // showdown tables or allocating a full tree and its training arrays.
    let board = layout.board();
    let deals: Vec<_> = (0..=NO_CARD)
        .map(|slot| {
            (0..52)
                .filter(|c| !board.contains(c) && *c as usize != slot)
                .map(|card| Deal {
                    card,
                    mirrors: Vec::new(),
                })
                .collect()
        })
        .collect();
    let widths = layout.ranges().map(<[_]>::len);
    let mut native = Builder::counter(
        layout.tree().spot(),
        Street::of(board.len()).unwrap(),
        widths,
        &deals,
    );
    native.build();
    assert_eq!(size.physical_nodes, native.nodes);
    println!(
        "{}  ·  {widths:?} hands  ·  median compile {:.1} µs (11 runs)",
        layout.tree().spot().board,
        times[5]
    );
    println!(
        "  native tree: {} nodes ({} bytes), template: {} nodes ({} bytes)",
        native.nodes,
        native.node_bytes,
        layout.nodes().len(),
        size.template_bytes
    );
    println!(
        "  regret + average: {} bytes projected, {} bytes native (includes forced rows)",
        size.payload_bytes, native.bytes
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let mut short: Spot = from_json(include_bytes!("flop.json"))?;
    short.board = "Ks 7d 7c".into();
    compare(short)?;
    compare(from_json(
        br#"{
        "board":"Qs 9h 4d", "pot":12, "stack":36, "max_memory_mb":1536,
        "oop_range":"22+,A2+,K5+,K2s+,Q7+,Q3s+,J8+,J4s+,T8+,T5s+,98,95s+,85s+,75s+,64s+,53s+,43s",
        "ip_range":"44+,A7+,A2s+,K9+,K5s+,Q9+,Q6s+,J9+,J7s+,T8+,97s+,86s+,75s+,65s,54s",
        "flop":{"bet":[50,100],"allin":false}, "turn":{"bet":[50],"allin":false},
        "river":{"bet":[50],"allin":false}, "raise_cap":0,
        "max_iterations":2000, "target_exploitability":0.1
    }"#,
    )?)
}
