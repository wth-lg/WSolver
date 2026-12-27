//! Run `cargo run --locked --release --example predictive`.
//! Compare local predictors on a suited turn. Gap is the mean unilateral
//! gain against the measured average strategies as a percentage of the pot.
use wsolver::{
    Spot, from_json,
    postflop::{Trainer, update::Predictive},
};

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(include_bytes!("turn.json"))?;
    spot.board = "Qs 9s 4s 2s".into();
    let cancel = false.into();
    for method in [
        Predictive::PcfrPlus,
        Predictive::PdcfrPlus,
        Predictive::Half,
    ] {
        let trainer = Trainer::with_suit_sharing(spot.clone(), &cancel)?;
        let mode = trainer.storage_mode();
        let peak = trainer.estimated_bytes_for(method, true);
        let report = trainer.run_with_reports(method, &cancel, |_| {})?;
        let result = report.outcome;
        assert_eq!(result.estimated_bytes, peak);
        println!(
            "{method:?}  {mode:?}  {peak} logical bytes  {} rounds  gap {:.6}%  {:?}",
            result.progress.iterations, result.progress.exploitability_pct, result.stopped
        );
    }
    Ok(())
}
