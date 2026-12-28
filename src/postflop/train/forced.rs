//! When every deal leads to a forced showdown, cache exact OOP half-pot
//! counts in place of the runout index. The opening board still handles folds.
use super::{Board, Layout, NodeKind, Runouts};
use crate::{
    equity::{river::Terminal, runouts::Index},
    postflop::Node,
};
use chop_solver::{eval::evaluate, range::Combo};

// Bound both pair comparisons and rank evaluations per board.
const HANDS: usize = 24;
const PAIRS: usize = 96;
const BLOCKED: u16 = u16::MAX;

pub(super) enum Tables {
    Full(Runouts),
    Forced(Showdown),
}

pub(super) struct Showdown {
    root: Board,
    shares: [u16; PAIRS],
    units: u16,
}

// The fixed table fits in the old index. Only the root board retains heap data.
const _: () = assert!(size_of::<Tables>() <= size_of::<Runouts>());

impl Tables {
    pub(super) fn board(&self, index: Index) -> &Board {
        match self {
            Self::Full(all) => all.board(index),
            Self::Forced(showdown) => &showdown.root,
        }
    }
}

// A one-action node on a later street is a forced check. Follow the
// actual children to get this line's commitments, even after a called shove.
pub(super) fn settlement(nodes: &[Node], mut id: usize) -> Option<[f32; 2]> {
    loop {
        id = match &nodes[id].kind {
            NodeKind::Chance {
                stride: 0, child, ..
            } => *child,
            NodeKind::Decision {
                own_cells: 0,
                actions,
                ..
            } => actions[0].child,
            NodeKind::Showdown { total } if total.iter().all(|v| v.is_finite() && *v >= 0.) => {
                return Some(*total);
            }
            _ => return None,
        };
    }
}

impl Showdown {
    pub(super) fn applies(layout: &Layout) -> bool {
        let board = layout.board();
        let [oop, ip] = layout.ranges();
        if board.len() == 5 || oop.len() * ip.len() > PAIRS || oop.len() + ip.len() > HANDS {
            return false;
        }
        for (id, node) in layout.nodes().iter().enumerate() {
            if matches!(node.kind, NodeKind::Chance { .. })
                && settlement(layout.nodes(), id).is_none()
            {
                return false;
            }
        }
        true
    }

    pub(super) fn build(
        layout: &Layout,
        check: impl Fn() -> Result<(), &'static str>,
    ) -> Result<Option<Self>, &'static str> {
        if !Self::applies(layout) {
            return Ok(None);
        }
        let board = layout.board();
        let [oop, ip] = layout.ranges();
        let mut shares = [0; PAIRS];
        for (row, a) in shares.chunks_mut(ip.len()).zip(oop) {
            for (score, b) in row.iter_mut().zip(ip) {
                if a.overlaps(b) {
                    *score = BLOCKED;
                }
            }
        }
        // Compute each live hand's rank once per final board, then compare
        // only compatible pairs. Ties contribute one unit and wins two.
        let mut deal = |turn, river| {
            let rank = |hand: &Combo| {
                let [a, b] = hand.cards;
                (!hand.holds(turn) && !hand.holds(river))
                    .then(|| evaluate(&[a, b, board[0], board[1], board[2], turn, river]))
            };
            let mut ranks = [None; HANDS];
            for (slot, hand) in ranks.iter_mut().zip(ip) {
                *slot = rank(hand);
            }
            for (row, hand) in shares.chunks_mut(ip.len()).zip(oop) {
                let Some(x) = rank(hand) else { continue };
                for (score, &y) in row.iter_mut().zip(&ranks[..ip.len()]) {
                    if *score != BLOCKED
                        && let Some(y) = y
                    {
                        *score += u16::from(x >= y) + u16::from(x > y);
                    }
                }
            }
        };
        let mut deck = (0..52).filter(|c| !board.contains(c));
        if board.len() == 3 {
            while let Some(turn) = deck.next() {
                for river in deck.clone() {
                    check()?;
                    deal(turn, river);
                }
            }
        } else {
            for river in deck {
                check()?;
                deal(board[3], river);
            }
        }
        // Two units per complete deal. No future action can distinguish
        // turn-river order, so count each flop completion only once.
        let units = if board.len() == 3 { 45 * 44 } else { 2 * 44 };
        Ok(Some(Self {
            root: Board::new(board, [oop, ip])?,
            shares,
            units,
        }))
    }

    pub(super) fn values(
        &self,
        hero: usize,
        reach: &[f32],
        terminal: Terminal,
        out: &mut [f32],
    ) -> Result<(), &'static str> {
        let total = terminal.committed;
        let net_pot = f64::from(terminal.pot) - f64::from(terminal.deduction);
        let own = f64::from(total[hero]);
        let other = f64::from(total[1 - hero]);
        if !reach.iter().all(|w| w.is_finite() && *w >= 0.) {
            return Err("reach must be finite and nonnegative");
        }
        let units = f64::from(self.units);
        let width = out.len();
        for (i, value) in out.iter_mut().enumerate() {
            let mut sum = 0.;
            for (j, &w) in reach.iter().enumerate() {
                let index = if hero == 0 {
                    i * reach.len() + j
                } else {
                    j * width + i
                };
                let score = self.shares[index];
                if score == BLOCKED {
                    continue;
                }
                let won = f64::from(if hero == 0 { score } else { self.units - score });
                // Charge the winner's share of the fee, half on ties.
                // Equal commitments cancel exactly on tied boards.
                let net = net_pot * won + (other * won - own * (units - won));
                sum += f64::from(w) * net;
            }
            *value = (sum / units) as f32;
            if !value.is_finite() {
                return Err("value exceeds f32 range");
            }
        }
        Ok(())
    }
}
