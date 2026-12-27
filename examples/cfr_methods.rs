//! Run `cargo run --release --locked --example cfr_methods`.
//! Compare measured average profiles on one turn tree. Each timing includes
//! setup and gap checks. A single run cannot establish a speed ranking.
use std::time::Instant;
use wsolver::{
    Spot, from_json,
    postflop::{Trainer, update::Schedule},
};

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(include_bytes!("turn.json"))?;
    spot.max_iterations = 80;
    spot.target_exploitability = 0.;
    let cancel = false.into();
    println!(
        "{}   OOP acts first. Gap is mean best-response gain as a percentage of the pot.",
        spot.board
    );
    for method in [
        Schedule::Stock,
        Schedule::Hs15,
        Schedule::Hs30,
        Schedule::CfrPlus,
        Schedule::DcfrPlus,
        Schedule::Dcfr,
    ] {
        let start = Instant::now();
        let trainer = Trainer::new(spot.clone(), &cancel)?;
        let bytes = trainer.payload_bytes();
        let result = trainer.run(method, &cancel, |_| {})?;
        let p = result.progress;
        println!(
            "{method:?}   {} rounds   gap {:.6}%   gains {:.6?} chips   {bytes} learned bytes   {:.1} ms",
            p.iterations,
            p.exploitability_pct,
            p.gain,
            start.elapsed().as_secs_f64() * 1000.
        );
    }
    Ok(())
}
