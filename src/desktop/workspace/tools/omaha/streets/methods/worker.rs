use super::super::{Spot, training::RULES};
use super::hand::{Key, Profile};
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
    pub profile: Option<Profile>,
}

// Keep the deal plan and ledger cache warm. Each run starts from scratch
// and releases its full strategy and response report before the next one.
pub(super) fn run(
    spot: Spot,
    prizes: bool,
    key: Option<Key>,
    tx: Sender<Row>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let betting = spot.checked_betting()?;
    let deals = spot.plan(cancel)?;
    let game = Prepared::new(&betting, &deals, spot.limits(), cancel)?.ok_or("Stopped")?;
    let watched = key
        .as_ref()
        .and_then(|k| game.lookup(k.node, k.hand, &k.board));
    if key.is_some() && watched.is_none() {
        return Err("The selected hand could not be located in this game.".to_owned());
    }
    let table = prizes.then(Spot::ledger).transpose()?;
    let prices = match &table {
        Some(table) => Some(
            game.prizes(table, spot.prize_options().cache, cancel)?
                .ok_or("Stopped")?,
        ),
        None => None,
    };
    // Reserve the full five minutes for a separate solve. The two
    // comparison modes use distinct training option types.
    let comparison_limit =
        (spot.work == super::super::spots::Work::Timed).then_some(Duration::from_secs(30));
    for method in RULES {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let row = if let Some(prices) = &prices {
            let mut options = spot.prize_options().training;
            options.schedule = method.schedule();
            options.time_limit = comparison_limit.or(options.time_limit);
            let s = match spot.training.order {
                UpdateOrder::Alternating => prices.train_alternating(options, cancel, |_| {}),
                UpdateOrder::Simultaneous => prices.train(options, cancel, |_| {}),
            }?
            .ok_or("Stopped")?;
            Row {
                stop: s.stopped,
                rounds: s.iterations,
                gap: s.mean_gain,
                profile: watched.as_ref().and_then(|row| {
                    let h = s.report.row(row.index)?;
                    Some(Profile::new(
                        &s.strategy[row.cells.clone()],
                        h.reach() > 0.,
                        h.action_change,
                    ))
                }),
                gains: s.report.seats.each_ref().map(|v| v.gain),
                elapsed: s.elapsed,
            }
        } else {
            let mut options = spot.train_options();
            options.schedule = method.schedule();
            options.time_limit = comparison_limit.or(options.time_limit);
            let s = match spot.training.order {
                UpdateOrder::Alternating => game.train_alternating(options, cancel, |_| {}),
                UpdateOrder::Simultaneous => game.train(options, cancel, |_| {}),
            }?
            .ok_or("Stopped")?;
            Row {
                stop: s.stopped,
                rounds: s.iterations,
                gap: s.report.gap_pct,
                profile: watched.as_ref().and_then(|row| {
                    let h = s.report.row(row.index)?;
                    Some(Profile::new(
                        &s.strategy[row.cells.clone()],
                        h.reach() > 0.,
                        h.action_ev,
                    ))
                }),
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
