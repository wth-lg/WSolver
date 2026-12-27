//! Run `cargo run --release --locked --example shared_solve`.
use std::sync::atomic::AtomicBool;
use wsolver::{
    Spot, from_json,
    postflop::{Trainer, update::Schedule},
};

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(include_bytes!("flop.json"))?;
    spot.board = "Qs 9s 4s".into();
    spot.oop_range = "AA:0.5,JTs".into();
    spot.ip_range = "KQs,KK".into();
    spot.river.bet.push(50.);
    spot.turn = Some(spot.river.clone());
    let cancel = AtomicBool::new(false);
    for build in [Trainer::new, Trainer::with_suit_sharing] {
        let trainer = build(spot.clone(), &cancel)?;
        let mode = trainer.storage_mode();
        let payload = trainer.payload_bytes();
        let result = trainer.run(Schedule::Stock, &cancel, |_| {})?;
        let p = result.progress;
        println!(
            "{mode:?}   {payload} learned bytes   {} estimated bytes   {:?} in {} rounds   EV {:.5?}   gap {:.6}%",
            result.estimated_bytes, result.stopped, p.iterations, p.ev, p.exploitability_pct
        );
    }
    Ok(())
}
