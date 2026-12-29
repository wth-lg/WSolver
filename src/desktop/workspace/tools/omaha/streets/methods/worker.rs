use super::super::{Spot, training::RULES};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::Duration,
};
use wsolver::equity::omaha::postflop::{Prepared, Stop, navigation::UpdateOrder};

pub(super) struct Row {
    pub stop: Stop,
    pub rounds: u32,
    pub gap: f64,
    pub gains: [f64; 2],
    pub elapsed: Duration,
}

// Keep the deal plan and ledger cache warm. Each run starts from scratch
// and releases its full strategy and response report before the next one.
pub(super) fn run(
    spot: Spot,
    prizes: bool,
    tx: Sender<Row>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let betting = spot.checked_betting()?;
    let deals = spot.plan(cancel)?;
    let game = Prepared::new(&betting, &deals, spot.limits(), cancel)?.ok_or("Stopped")?;
    let table = prizes.then(Spot::ledger).transpose()?;
    let prices = match &table {
        Some(table) => Some(
            game.prizes(table, spot.prize_options().cache, cancel)?
                .ok_or("Stopped")?,
        ),
        None => None,
    };
    for method in RULES {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let row = if let Some(prices) = &prices {
            let mut options = spot.prize_options().training;
            options.schedule = method.schedule();
            let s = match spot.training.order {
                UpdateOrder::Alternating => prices.train_alternating(options, cancel, |_| {}),
                UpdateOrder::Simultaneous => prices.train(options, cancel, |_| {}),
            }?
            .ok_or("Stopped")?;
            Row {
                stop: s.stopped,
                rounds: s.iterations,
                gap: s.mean_gain,
                gains: s.report.seats.each_ref().map(|v| v.gain),
                elapsed: s.elapsed,
            }
        } else {
            let mut options = spot.train_options();
            options.schedule = method.schedule();
            let s = match spot.training.order {
                UpdateOrder::Alternating => game.train_alternating(options, cancel, |_| {}),
                UpdateOrder::Simultaneous => game.train(options, cancel, |_| {}),
            }?
            .ok_or("Stopped")?;
            Row {
                stop: s.stopped,
                rounds: s.iterations,
                gap: s.report.gap_pct,
                gains: s.report.seats.each_ref().map(|v| v.gain),
                elapsed: s.elapsed,
            }
        };
        if tx.send(row).is_err() {
            break;
        }
    }
    Ok(())
}
