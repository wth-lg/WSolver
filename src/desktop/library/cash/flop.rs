//! Quote the frozen chart and the same physical game as the built-in studies.
mod view;
pub(super) use view::{ENTRY, Picker, count, grid};

use super::{Index, Setup, Study};
use crate::desktop::model::{Compact, Limits, chips, menus::Menus};
use chop_solver::cards::{Card, card_name};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::{postflop::Preflight, table::heads_up::cash};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Request {
    line: usize,
    board: [Card; 3],
}

pub(super) struct Preview {
    pub(super) request: Request,
    setup: Setup,
    ready: Option<Study>,
    prior: f64,
    given: f64,
    hands: [usize; 2],
    pairs: usize,
    bytes: usize,
}

impl Request {
    pub(super) fn prepare(self, index: &Index, stop: &AtomicBool) -> Result<Box<Preview>, String> {
        let line = cash::LINES.get(self.line).ok_or("Choose a preflop line.")?;
        let flop = cash::flop(line, self.board, stop)?.ok_or("Cancelled")?;
        let mut menus = Menus::new(0, "50");
        menus.cap = 0;
        for seat in menus.streets[2].iter_mut().flatten() {
            seat.bets = "75".into();
        }
        let setup = Setup {
            board: self.board.map(card_name).join(" "),
            pot: chips(flop.pot_bb()),
            stack: chips(flop.stack_bb()),
            oop: flop.oop.text(),
            ip: flop.ip.text(),
            bets: "50".into(),
            menus: Some(Box::new(menus)),
            threads: "16".into(),
            target: "0.1".into(),
            limits: Limits {
                compact: Some(Compact::Stock),
                max_iterations: 500,
                max_seconds: 60,
                max_memory_mb: Limits::COMPACT_MIB,
                isomorphism: false,
                ..Default::default()
            },
            line: vec![],
        };
        let tree = setup.study_tree()?;
        let estimate = Preflight::new(tree.spot().clone(), setup.limits.sharing(), stop)?
            .estimate(Compact::Stock.schedule())?;
        if !estimate.fits_with_reports() {
            return Err(
                "This game exceeds the memory limit with reports. Choose another line.".into(),
            );
        }
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        // A leaf identifies one ordered line in the pinned HU20 tree. Equal pots do not.
        let mut matches = index.items.iter().enumerate().filter(|(_, item)| {
            item.source.parent == "hu20"
                && item.source.node == Some(flop.node)
                && item.board == setup.board
        });
        const UNVERIFIED: &str =
            "Couldn’t verify this result. Your Study is unchanged. Choose another line or flop.";
        let ready = if let Some((i, _)) = matches.next() {
            if matches.next().is_some() {
                return Err(UNVERIFIED.into());
            }
            let (stored, study) = index.open(i).map_err(|_| UNVERIFIED)?;
            if stored != setup {
                return Err(UNVERIFIED.into());
            }
            Some(study)
        } else {
            None
        };
        Ok(Box::new(Preview {
            request: self,
            setup,
            ready,
            prior: flop.preflop_probability,
            given: flop.probability,
            hands: [flop.oop.combos.len(), flop.ip.combos.len()],
            pairs: flop.positive_pairs,
            bytes: estimate.with_reports_bytes,
        }))
    }
}
