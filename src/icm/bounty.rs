//! Price one heads-up transfer in a field of 2–10 players. Everyone else sits out.
//! Supply stacks before posting. Express whole outstanding heads in the same
//! units as regular prizes. Leave previously banked cash out of both pools.
//!
//! Only winning a player's [last chips](https://www.pokerstars.com/poker/tournaments/rules/)
//! earns the knockout. We use the [fixed and half-progressive rules](https://www.pokerstars.com/poker/learn/news/whats-the-difference-between-ko-pko-and-tko-poker/)
//! and award the champion their entire remaining head in either format.
//! Amounts are continuous, with no odd-chip rounding, side pots or dead money.
//!
//! ```
//! use wsolver::icm::bounty::{calculate, Future, Kind};
//! let table = calculate(&[120., 80., 100.], &[120., 60.], &[30., 20., 50.],
//!                       Kind::Progressive, Future::Proportional)?;
//! let risk = table.all_in(0, 1)?;
//! let winner = &risk.after_win[0];
//! assert_eq!((winner.cash, winner.head, winner.future), (10., 40., 60.));
//! let fold = table.transfer(0, 1, -10.)?;
//! assert_eq!((fold[0].stack, fold[1].cash), (110., 0.));
//! # Ok::<(), String>(())
//! ```

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The full head is paid in cash.
    Fixed,
    /// Half is paid in cash and half moves to the winner's head.
    Progressive,
}

impl Kind {
    fn claimable(self, head: f64) -> f64 {
        match self {
            Self::Fixed => head,
            Self::Progressive => head * 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Future {
    /// Add only bounty cash from this hand to ICM, including the champion's claim.
    ImmediateOnly,
    /// Multiply each survivor's post-hand chip share by the total of all
    /// outstanding heads after the cash payment.
    /// This [proportional model](https://blog.gtowizard.com/bounty-models-explained-solving-knockout-tournaments/)
    /// ignores positions, skill and who can cover whom on subsequent hands.
    Proportional,
}

/// One seat after settlement. A busted player still receives the last prize.
#[derive(Debug, Clone, PartialEq)]
pub struct Seat {
    pub stack: f64,
    /// Ordinary ICM equity, including the guaranteed payout.
    pub regular: f64,
    /// Bounty cash earned this hand, including any final claim.
    pub cash: f64,
    /// Whole head still outstanding, including any progressive carry.
    pub head: f64,
    /// Part of this head paid immediately to a player eliminating this seat.
    pub claimable: f64,
    /// Estimated later bounty receipts under the chosen scenario.
    pub future: f64,
}

impl Seat {
    /// Head and claimable describe the outstanding pool. Neither is extra income.
    pub fn total(&self) -> f64 {
        self.regular + self.cash + self.future
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BreakEven {
    /// Win probability preserving starting value. Zero means a loss costs
    /// nothing under this scenario and a win pays extra.
    Probability(f64),
    /// Neither outcome changes the selected seat's value.
    Indifferent,
    /// A change is too small relative to the winning value or the
    /// denominator is outside the normal floating-point range.
    Unresolved,
}

/// Each vector follows the original seat order. Win and loss refer to hero.
#[derive(Debug)]
pub struct AllIn {
    pub effective_stack: f64,
    pub before: Vec<Seat>,
    pub after_win: Vec<Seat>,
    pub after_loss: Vec<Seat>,
    pub break_even: BreakEven,
}

#[derive(Debug)]
pub struct Table {
    field: super::Tournament,
    heads: Vec<f64>,
    pool: f64,
    kind: Kind,
    future: Future,
}

/// Use [ordinary ICM](super::calculate) stack and payout rules. For a
/// bounty-only event pass `&[0.]`. Supply one nonnegative head per seat.
/// Positive heads must be normal and the combined prize pool must be finite.
pub fn calculate(
    stacks: &[f64],
    payouts: &[f64],
    heads: &[f64],
    kind: Kind,
    future: Future,
) -> Result<Table, String> {
    let field = super::calculate(stacks, payouts)?;
    if heads.len() != stacks.len()
        || heads
            .iter()
            .any(|&h| !h.is_finite() || h < 0. || h.is_subnormal())
    {
        return Err(
            "supply one finite nonnegative head per seat, excluding subnormal amounts".into(),
        );
    }
    let pool = heads.iter().sum::<f64>();
    if !(pool + payouts.iter().sum::<f64>()).is_finite() {
        return Err("combined prize and bounty pool is out of range".into());
    }
    Ok(Table {
        field,
        heads: heads.to_vec(),
        pool,
        kind,
        future,
    })
}

// Check the movement itself. A tiny post can round to different amounts at
// the two seats even when the field total looks unchanged. Subtract the
// larger operand first and retain at least half of f64's precision.
fn adjust(balance: f64, delta: f64) -> Result<f64, String> {
    let value = balance + delta;
    let (large, small) = if delta.abs() > balance {
        (delta, balance)
    } else {
        (balance, delta)
    };
    if !value.is_finite() || ((value - large) - small).abs() > small.abs() * f64::EPSILON.sqrt() {
        return Err("chip or bounty change too small or out of range".into());
    }
    Ok(value)
}

impl Table {
    fn effective(&self, hero: usize, opponent: usize) -> Result<f64, String> {
        let players = self.field.players();
        if hero == opponent || hero >= players.len() || opponent >= players.len() {
            return Err("select two different seats in this tournament".into());
        }
        Ok(players[hero].stack.min(players[opponent].stack))
    }

    /// Net chips won by hero from opponent, with both seats zero-based.
    /// Use zero for a tie or baseline, a negative own post for a fold and
    /// a positive opponent post for a steal. Posts must be strictly below
    /// the smaller stack. Only a decisive all-in can transfer that full amount.
    /// Returns every seat in input order. Each quote starts from the original table.
    /// Rejects a successor outside ICM limits or a chip or bounty movement
    /// whose rounding error exceeds `sqrt(f64::EPSILON)` times the smaller amount.
    pub fn transfer(&self, hero: usize, opponent: usize, chips: f64) -> Result<Vec<Seat>, String> {
        let risk = self.effective(hero, opponent)?;
        if !chips.is_finite() || chips.abs() > risk {
            return Err("transfer must be finite and within the smaller stack".into());
        }
        let (winner, loser) = if chips < 0. {
            (opponent, hero)
        } else {
            (hero, opponent)
        };
        let mut heads = self.heads.clone();
        let mut cash = 0.;
        let updated;
        let players = if chips == 0. {
            self.field.players()
        } else {
            let mut stacks: Vec<_> = self.field.players().iter().map(|p| p.stack).collect();
            stacks[winner] = adjust(stacks[winner], chips.abs())?;
            stacks[loser] = adjust(stacks[loser], -chips.abs())?;
            if stacks[loser] == 0. {
                let knocked_out = std::mem::take(&mut heads[loser]);
                if stacks.len() == 2 {
                    // The final winner also collects their own head and any carry.
                    cash = adjust(std::mem::take(&mut heads[winner]), knocked_out)?;
                } else {
                    cash = self.kind.claimable(knocked_out);
                    heads[winner] = adjust(heads[winner], knocked_out - cash)?;
                }
            }
            updated = super::evaluate(&stacks, &self.field.payouts)?;
            &updated
        };
        let remaining: f64 = heads.iter().sum();
        let total_chips: f64 = players.iter().map(|p| p.stack).sum();
        let projected = match self.future {
            Future::ImmediateOnly => 0.,
            Future::Proportional => remaining,
        };
        let mut seats = Vec::with_capacity(players.len());
        for (i, (p, head)) in players.iter().zip(heads).enumerate() {
            let seat = Seat {
                stack: p.stack,
                regular: p.expected_prize,
                cash: if i == winner { cash } else { 0. },
                head,
                claimable: self.kind.claimable(head),
                future: (p.stack / total_chips) * projected,
            };
            if !seat.total().is_finite() || (projected > 0. && p.stack > 0. && seat.future == 0.) {
                return Err("seat value out of range".into());
            }
            seats.push(seat);
        }
        let allocated: f64 = seats.iter().map(|s| s.future).sum();
        if (cash + remaining - self.pool).abs() > 1e-12 * self.pool
            || (allocated - projected).abs() > 1e-12 * projected
        {
            return Err("cannot conserve bounties at this precision".into());
        }
        Ok(seats)
    }

    /// Price both directions for the smaller starting stack. The break-even
    /// comparison assumes no posts, no ties and no change on folding.
    /// Use [Self::transfer] separately for a posted fold. The threshold
    /// does not account for card equity or strategic responses.
    pub fn all_in(&self, hero: usize, opponent: usize) -> Result<AllIn, String> {
        let effective_stack = self.effective(hero, opponent)?;
        let before = self.transfer(hero, opponent, 0.)?;
        let after_win = self.transfer(hero, opponent, effective_stack)?;
        let after_loss = self.transfer(hero, opponent, -effective_stack)?;
        let win = &after_win[hero];
        let (mut gain, mut loss) = self.field.prize_changes(
            effective_stack,
            before[hero].regular,
            win.regular,
            after_loss[hero].regular,
        );
        let flat = self.field.payouts[0] == self.field.payouts[before.len() - 1];
        let break_even = if flat && before[hero].future == 0. {
            if win.cash == 0. {
                BreakEven::Indifferent
            } else {
                BreakEven::Probability(0.)
            }
        } else {
            match self.future {
                Future::ImmediateOnly => gain += win.cash,
                Future::Proportional => {
                    // The chip transfer moves the same pool share in either direction.
                    // Winning cash removes our own post-win share of it from future EV.
                    // When our opponent collects cash we are out, with no future EV.
                    let chips: f64 = before.iter().map(|s| s.stack).sum();
                    let swing = effective_stack / chips * self.pool;
                    let others: f64 = after_win
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != hero)
                        .map(|(_, s)| s.stack)
                        .sum();
                    gain += swing + others / chips * win.cash;
                    loss += swing;
                }
            }
            if gain.min(loss) <= win.total() * 1e-12 || !(gain + loss).is_normal() {
                BreakEven::Unresolved
            } else {
                BreakEven::Probability(loss / (gain + loss))
            }
        };
        Ok(AllIn {
            effective_stack,
            before,
            after_win,
            after_loss,
            break_even,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_claim_and_zero_head_comparison() {
        let price = |heads: &[f64]| {
            calculate(
                &[1., 2.],
                &[1e15 + 10_000., 1e15],
                heads,
                Kind::Progressive,
                Future::ImmediateOnly,
            )
            .unwrap()
            .all_in(0, 1)
            .unwrap()
        };
        // Subtracting rounded prize totals would disturb the even threshold.
        assert_eq!(price(&[0., 0.]).break_even, BreakEven::Probability(0.5));
        let q = price(&[12., 8.]);
        assert_eq!(q.after_win[0].cash, 0.);
        assert_eq!(q.after_loss[1].cash, 20.);
        assert!(q.after_loss.iter().all(|s| s.head == 0. && s.future == 0.));
    }
}
