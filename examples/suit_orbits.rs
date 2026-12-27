//! Run `cargo run --release --locked --example suit_orbits`.
//! Check down a unit pot from the turn with suit-invariant starting reaches.
use chop_solver::{
    cards::{card_name, parse_board},
    range::parse_range,
};
use std::sync::atomic::AtomicBool;
use wsolver::equity::{river::Terminal, runouts::Runouts, symmetry::Symmetry};

fn main() -> Result<(), String> {
    let board = parse_board("Qs9s4s2s")?;
    let us = parse_range("AKs,JJ:0.5", &board)?;
    let them = parse_range("AKs:0.5,TT,QQ", &board)?;
    let ranges = [us.as_slice(), them.as_slice()];
    let suits = Symmetry::new(&board, ranges)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .map_err(|e| e.to_string())?;
    let tree = Runouts::new(&board, ranges, &pool, 1 << 20, &AtomicBool::new(false))?;
    let root = Runouts::ROOT;
    let rivers = tree.children(root);
    let legal = tree.denominator(root).unwrap() as f64;
    let reach: Vec<_> = them.iter().map(|h| h.weight).collect();
    let mut mass = vec![0.; us.len()];
    tree.board(root).compatible(0, &reach, &mut mass)?;

    let mut values = vec![0.; us.len()];
    let mut sums = vec![0_f64; us.len()];
    for orbit in suits.root().orbits() {
        let i = rivers
            .binary_search_by_key(&orbit.representative(), |child| child.card)
            .unwrap();
        tree.board(rivers[i].index)
            .values(0, &reach, Terminal::new(1., [0.; 2]), &mut values)?;
        for &card in orbit.members() {
            let map = suits.root().get(card).unwrap().map;
            for (sum, &source) in sums.iter_mut().zip(map.inverse_rows(0)) {
                *sum += f64::from(values[source as usize]);
            }
        }
    }
    println!(
        "{} representative evaluations for {} physical rivers",
        suits.root().orbits().len(),
        rivers.len()
    );
    for ((hand, sum), mass) in us.iter().zip(sums).zip(mass) {
        let [a, b] = hand.cards.map(card_name);
        println!(
            "{a}{b} check-down equity {:.6}%",
            100. * sum / legal / f64::from(mass)
        );
    }
    Ok(())
}
