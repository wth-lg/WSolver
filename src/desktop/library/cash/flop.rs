//! Quote a new physical flop with the preflop assumptions of the selected game.
mod view;
pub(super) use view::{ENTRY, Picker, count, grid};

use super::{Family, INVALID, Setup, Study, deep, picker::heads_up};
use crate::desktop::model::{Compact, Limits, chips, menus::Menus};
use chop_solver::{
    cards::{Card, card_name},
    range::parse_range,
};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::{postflop::Preflight, table::heads_up::cash};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Line {
    HeadsUp(usize),
    Six(Family),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Request {
    line: Line,
    board: [Card; 3],
}

pub(super) struct Preview {
    pub(super) request: Request,
    setup: Setup,
    ready: Option<Study>,
    saved_order: Option<&'static str>,
    chance: Option<[f64; 2]>,
    hands: [usize; 2],
    pairs: usize,
    bytes: usize,
}

impl Request {
    pub(super) fn prepare(
        self,
        stop: &AtomicBool,
        destination: Option<wsolver::navigation::Decision>,
    ) -> Result<Box<Preview>, String> {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let mut chance = None;
        let mut ready = None;
        let board = self.board.map(card_name).join(" ");
        // The public flop is unordered. Snapshots and the editable draft
        // both preserve input order, so only offer to reorder explicitly.
        let mut saved_order = None;
        let mut exact = |candidate: &'static str| -> Result<bool, &'static str> {
            let cards = super::parse_board(candidate).map_err(|_| INVALID)?;
            if cards.len() != 3 || !self.board.iter().all(|c| cards.contains(c)) {
                return Ok(false);
            }
            if saved_order.replace(candidate).is_some() {
                return Err(INVALID);
            }
            Ok(candidate == board)
        };
        let (pot, stack, [oop, ip], hands, pairs) = match self.line {
            Line::HeadsUp(i) => {
                let line = cash::LINES.get(i).ok_or("Choose a preflop line.")?;
                let flop = cash::flop(line, self.board, stop)?.ok_or("Cancelled")?;
                chance = Some([flop.preflop_probability, flop.probability]);
                let index = heads_up()?;
                // A leaf identifies one ordered line in the pinned HU20 tree. Equal pots do not.
                for (row, item) in index.items.iter().enumerate() {
                    if item.source.parent == "hu20"
                        && item.source.node == Some(flop.node)
                        && exact(&item.board)?
                    {
                        ready = Some(index.open(row)?);
                    }
                }
                (
                    flop.pot_bb(),
                    flop.stack_bb(),
                    [flop.oop.text(), flop.ip.text()],
                    [flop.oop.combos.len(), flop.ip.combos.len()],
                    flop.positive_pairs,
                )
            }
            Line::Six(family) => {
                let index = deep::Index::get()?;
                let item = &index.items[family.rows().start];
                // Recover factors before removing cards. A saved setup alone
                // omits the hands that hit its own flop.
                let ranges = family.ranges()?;
                let first = parse_range(&ranges[0], &self.board)?;
                let second = parse_range(&ranges[1], &self.board)?;
                let pairs = first
                    .iter()
                    .map(|a| second.iter().filter(|b| !a.overlaps(b)).count())
                    .sum();
                for row in family.rows() {
                    if exact(&index.items[row].board)? {
                        ready = Some(index.open(row)?);
                    }
                }
                (
                    item.pot,
                    item.stack,
                    ranges,
                    [first.len(), second.len()],
                    pairs,
                )
            }
        };
        let six = matches!(self.line, Line::Six(_));
        let mut menus = Menus::new(0, "50");
        menus.cap = 0;
        for seat in menus.streets[2].iter_mut().flatten() {
            seat.bets = "75".into();
        }
        let mut setup = Setup {
            board,
            pot: chips(pot),
            stack: chips(stack),
            oop,
            ip,
            bets: "50".into(),
            menus: Some(Box::new(menus)),
            threads: if six { "8" } else { "16" }.into(),
            target: "0.1".into(),
            limits: Limits {
                compact: Some(Compact::Stock),
                max_iterations: 500,
                max_seconds: 60,
                max_memory_mb: if six { 1024 } else { Limits::COMPACT_MIB },
                isomorphism: false,
                ..Default::default()
            },
            line: vec![],
        };
        let ready = if let Some((stored, study)) = ready {
            // Family::ranges has already compared every unblocked hand
            // with the physical list in each of this family's saved setups.
            if six {
                setup.oop.clone_from(&stored.oop);
                setup.ip.clone_from(&stored.ip);
            }
            if setup != stored {
                return Err(INVALID.into());
            }
            Some(study)
        } else {
            None
        };
        let tree = setup.study_tree()?;
        if let Some(expected) = destination {
            // Only a missing physical board can arrive from a filter.
            // Keep the full game at its root and change the initial view.
            let node = tree.decision(&expected.line).map_err(|_| INVALID)?;
            if ready.is_some()
                || node.player != expected.player
                || node.choices.len() != expected.choices.len()
                || node
                    .choices
                    .iter()
                    .zip(&expected.choices)
                    .any(|(a, b)| a.key != b.key || a.action != b.action)
            {
                return Err(INVALID.into());
            }
            setup.line = expected.line;
        }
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
        Ok(Box::new(Preview {
            request: self,
            setup,
            saved_order: saved_order.filter(|_| ready.is_none()),
            ready,
            chance,
            hands,
            pairs,
            bytes: estimate.with_reports_bytes,
        }))
    }
}
