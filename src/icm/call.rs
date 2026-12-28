//! Price a recorded preflop call against one all-in for after-session study.
//!
//! [BUBBLE] is an editable JSON example. Showdown rates are hypotheses in
//! basis points (10,000 = 100%). No cards, ranges or future play are inferred.
//! Other tables keep their chips. Regular prizes use exact small-field ICM.
//!
//! Supply 2–6 dealt seats and up to 10 players in total. At most two raises
//! are supported. The hero must act last against one all-in and be eligible
//! for the entire matched pot. Odd chips go clockwise left of the button.
//!
//! ```
//! use wsolver::icm::call::{price, BUBBLE};
//! let report = price(BUBBLE)?;
//! assert_eq!((report.gross_pot, report.cost, report.call_pot), (28, 8, 25));
//! assert_eq!(report.observed.win.uncalled, Some((1, 11)));
//! assert_eq!(report.observed.tie.stacks[report.hero], 13);
//! assert!((report.observed.chips.delta - 3.02).abs() < 1e-10);
//! let mut spot = report.spot;
//! spot.win_bp = 5000;
//! spot.loss_bp = 4600;
//! let again = spot.price()?;
//! assert!(again.observed.prizes.delta < 0.);
//! assert!(again.alternative.unwrap().prizes.delta > 0.);
//! # Ok::<(), String>(())
//! ```

mod input;
pub use input::{BUBBLE, Payment, Seat, Spot, price};

use crate::table::{
    Action, Node,
    train::{FieldSettlement, TournamentField},
};

/// Indices and endpoint vectors follow table order then outside order.
#[derive(Debug)]
pub struct Report {
    pub spot: Spot,
    pub hero: usize,
    pub opponent: usize,
    /// All chips in the middle before deciding, including any unmatched bet.
    pub gross_pot: u64,
    /// Extra chips actually payable, capped by the hero's stack.
    pub cost: u32,
    /// Amounts awarded after removing the respective uncalled returns.
    pub fold_pot: u64,
    pub call_pot: u64,
    pub observed: Outcomes,
    /// Same hand, odds and ladder with only outside chips redistributed.
    pub alternative: Option<Outcomes>,
}

/// Each endpoint includes full stacks, expected prizes (`gross`) and the refund.
/// `received` already includes the refund. A busted player earns the last prize.
#[derive(Debug)]
pub struct Outcomes {
    pub fold: FieldSettlement,
    pub win: FieldSettlement,
    pub tie: FieldSettlement,
    pub loss: FieldSettlement,
    pub chips: Comparison,
    pub prizes: Comparison,
}

/// Hero's expected stack or expected prize under the supplied rates.
#[derive(Debug)]
pub struct Comparison {
    pub call: f64,
    /// Call minus fold in the same units.
    pub delta: f64,
    pub threshold: Threshold,
}

/// Vary outright wins from zero to one minus the fixed tie probability.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Threshold {
    /// `win` is the unconditional chance of winning outright. `equity` adds
    /// half the tie probability. The actual split includes any odd chip.
    BreakEven { win: f64, equity: f64 },
    /// Every feasible win probability gives the same value as folding.
    Indifferent,
    /// Calling is worth more throughout the feasible interval.
    AlwaysAhead,
    /// Calling is worth less throughout the feasible interval.
    AlwaysBehind,
}

impl Spot {
    /// Validate and replay the edited hand. Both choices must end betting.
    /// Reject prize differences too small to distinguish at f64 precision.
    pub fn price(self) -> Result<Report, String> {
        let (game, hero) = self.game()?;
        let stacks: Vec<_> = self.outside.iter().map(|seat| seat.stack).collect();
        let payouts: Vec<_> = self.payouts.iter().copied().map(f64::from).collect();
        let field = |outside: &[u32]| TournamentField::new(&game.stacks, outside, &payouts);
        let observed = field(&stacks)?;
        let alternative = self.alternate_outside.as_deref().map(field).transpose()?;

        let tree = crate::table::Tree::new(&game, 16_384)?;
        let node = self.replay(&tree)?;
        if node.actor() != Some(hero) || node.live_mask().count_ones() != 2 {
            return Err(
                "Stop at the hero's turn with only one other player left in the hand.".into(),
            );
        }
        let opponent = (node.live_mask() ^ (1 << hero)).trailing_zeros() as usize;
        if node.bets()[opponent] + game.ante != game.stacks[opponent] {
            return Err("The other player must already be all-in.".into());
        }
        let close = |action| {
            node.play(hero, action)
                .ok()
                .filter(|n| n.actor().is_none())
                .ok_or("Choose a spot where both folding and calling close the action.")
        };
        let fold = close(Action::Fold)?;
        let call = close(Action::Call)?;
        let cost = call.bets()[hero] - node.bets()[hero];
        let settle = |field: &TournamentField| self.outcomes(field, hero, opponent, fold, call);
        let observed = settle(&observed)?;
        let alternative = alternative.as_ref().map(settle).transpose()?;
        let gross_pot = observed
            .fold
            .committed
            .iter()
            .copied()
            .map(u64::from)
            .sum::<u64>();
        let refund = |s: &FieldSettlement| s.uncalled.map_or(0, |(_, n)| u64::from(n));
        let fold_pot = gross_pot - refund(&observed.fold);
        let call_pot = gross_pot + u64::from(cost) - refund(&observed.win);
        if observed.win.received[hero] != call_pot {
            return Err("Choose a call where the hero can win the whole matched pot.".into());
        }
        Ok(Report {
            spot: self,
            hero,
            opponent,
            gross_pot,
            cost,
            fold_pot,
            call_pot,
            observed,
            alternative,
        })
    }

    fn outcomes(
        &self,
        field: &TournamentField,
        hero: usize,
        opponent: usize,
        fold: Node<'_>,
        call: Node<'_>,
    ) -> Result<Outcomes, String> {
        let mut ranks = vec![0; field.dealt()];
        ranks[opponent] = 1;
        let fold = field.settle(fold, &ranks)?;
        let loss = field.settle(call, &ranks)?;
        ranks[hero] = 1;
        let tie = field.settle(call, &ranks)?;
        ranks[hero] = 2;
        let win = field.settle(call, &ranks)?;

        let calls = [&win, &tie, &loss];
        let stack = fold.stacks[hero] as f64;
        let chips = self.compare(stack, calls.map(|s| s.stacks[hero] as f64 - stack));
        let payouts = field.payouts();
        let floor = payouts[payouts.len() - 1];
        let spread = payouts[0] - floor;
        let prizes = if payouts[1] == floor && spread > 0. {
            // Only first pays a premium. Scale once so chip ties stay ties.
            let total: f64 = field.stacks().iter().copied().map(f64::from).sum();
            let delta = chips.delta * (spread / total);
            Comparison {
                call: fold.gross[hero] + delta,
                delta,
                threshold: chips.threshold,
            }
        } else {
            // Field changes exclude the guaranteed last prize before subtraction.
            let changes = calls.map(|s| s.changes[hero] - fold.changes[hero]);
            if spread > 0. && changes[0] - changes[2] <= spread * 1e-12 {
                return Err("The prize difference is too small to price reliably.".into());
            }
            self.compare(fold.gross[hero], changes)
        };
        Ok(Outcomes {
            fold,
            win,
            tie,
            loss,
            chips,
            prizes,
        })
    }

    fn compare(&self, fold: f64, [won, split, lost]: [f64; 3]) -> Comparison {
        let [win, tie, loss] = [self.win_bp, self.tie_bp, self.loss_bp].map(f64::from);
        let delta = (win * won + tie * split + loss * lost) / 10_000.;
        let low = (win + loss) * lost + tie * split;
        let high = (win + loss) * won + tie * split;
        let threshold = if low > 0. {
            Threshold::AlwaysAhead
        } else if high < 0. {
            Threshold::AlwaysBehind
        } else if low == high {
            Threshold::Indifferent
        } else {
            let win = low.abs() / (10_000. * (won - lost));
            Threshold::BreakEven {
                win,
                equity: win + tie / 20_000.,
            }
        };
        Comparison {
            call: fold + delta,
            delta,
            threshold,
        }
    }
}
