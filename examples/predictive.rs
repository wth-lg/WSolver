//! Run `cargo run --locked --release --example predictive`.
//! Reopen results on a suited turn. Keep the original spot, local predictor
//! and requested sharing alongside the report. Gap is the mean unilateral
//! gain against the measured average strategies as a percentage of the pot.
use wsolver::{
    Spot, from_json,
    navigation::{Method, Tree},
    postflop::{sharing::Mode, update::Predictive},
};

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(include_bytes!("turn.json"))?;
    spot.board = "Qs 9s 4s 2s".into();
    let tree = || Tree::new(spot.clone());
    let requested = Mode::Suits;
    for method in [
        Predictive::PcfrPlus,
        Predictive::PdcfrPlus,
        Predictive::Half,
    ] {
        let bytes = tree()?
            .solve_compact(method, requested, &false.into(), |_| {})?
            .compact_snapshot()?;
        let saved = tree()?.restore_compact(&bytes, method, requested)?;
        let Method::Compact(info) = saved.method() else {
            unreachable!()
        };
        println!(
            "{:?}  {:?}  {} learned bytes  {} logical bytes  {} rounds  gap {:.6}%  {:?}",
            info.schedule,
            info.storage,
            info.payload_bytes,
            info.estimated_bytes,
            info.progress.iterations,
            info.progress.exploitability_pct,
            saved.solution().stopped
        );
    }
    Ok(())
}
