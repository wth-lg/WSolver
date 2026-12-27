//! Run `cargo run --release --locked --example runout_values`.
//! Check down a unit pot from the flop, with no betting or rake.

use std::sync::atomic::AtomicBool;
use wsolver::{
    Spot,
    equity::{river::Terminal, runouts::Runouts},
    from_json,
    postflop::Layout,
};

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(include_bytes!("flop.json"))?;
    spot.oop_range = "7s7h,6h5h:0.25".into();
    spot.ip_range = "AhKh,7h7s:0.5".into();
    let layout = Layout::new(spot)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .map_err(|e| e.to_string())?;
    let board = layout.board();
    let ranges = layout.ranges();
    let bound = Runouts::estimate(board, ranges)?;
    let tree = Runouts::new(board, ranges, &pool, 8 << 20, &AtomicBool::new(false))?;
    let [us, them] = ranges;
    let reach: Vec<_> = them.iter().map(|h| h.weight).collect();
    let mut out = vec![0.; us.len()];
    let weighted = |values: &[f32]| {
        us.iter()
            .zip(values)
            .map(|(hand, &v)| f64::from(hand.weight) * f64::from(v))
            .sum::<f64>()
    };

    let root = Runouts::ROOT;
    tree.board(root).compatible(0, &reach, &mut out)?;
    let mass = weighted(&out);
    let showdown = Terminal::new(1., [0.; 2]);
    let mut value = 0.;
    for turn in tree.children(root) {
        let mut sum = 0.;
        for river in tree.children(turn.index) {
            tree.board(river.index)
                .values(0, &reach, showdown, &mut out)?;
            sum += weighted(&out);
        }
        // Blocked deals already contribute zero. Divide by legal cards per deal.
        value += sum / tree.denominator(turn.index).unwrap() as f64;
    }
    let equity = value / tree.denominator(root).unwrap() as f64 / mass;
    println!(
        "{} plans, {} bytes retained, {bound} projected",
        tree.plan_count(),
        tree.retained_bytes()
    );
    println!(
        "OOP check-down equity {:.6}% (deal mass {mass})",
        100. * equity
    );
    Ok(())
}
