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
    chance: Option<[f64; 2]>,
    hands: [usize; 2],
    pairs: usize,
    bytes: usize,
}

impl Request {
    pub(super) fn prepare(self, stop: &AtomicBool) -> Result<Box<Preview>, String> {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let mut chance = None;
        let mut ready = None;
        let board = self.board.map(card_name).join(" ");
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
                        && item.board == board
                    {
                        if ready.is_some() {
                            return Err(INVALID.into());
                        }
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
                    if index.items[row].board == board {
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
            ready,
            chance,
            hands,
            pairs,
            bytes: estimate.with_reports_bytes,
        }))
    }
}
