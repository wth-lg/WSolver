//! Exact Malmuth-Harville independent chip model for tournament prizes.
//! Each next place goes to a remaining seat in proportion to its chips.
//! The model assumes equal skill and uses no hand or betting information.

pub mod bounty;
pub mod call;
pub mod field;
pub mod postflop;
pub mod sheet;
pub mod shove;

#[derive(Debug)]
pub struct Player {
    pub stack: f64,
    /// Probability of each place in order, starting with first.
    pub finish: Vec<f64>,
    /// Expected amount in the same units as the payouts.
    pub expected_prize: f64,
    /// Fraction of the prize pool, undefined for an all-zero payout list.
    pub prize_share: Option<f64>,
}

#[derive(Debug)]
pub struct Tournament {
    players: Vec<Player>,
    payouts: Vec<f64>,
}

/// Prize changes for the first seat in an ordered pair.
#[derive(Debug)]
pub struct AllIn {
    /// Chips transferred in either direction.
    pub effective_stack: f64,
    pub before: f64,
    pub after_win: f64,
    pub after_loss: f64,
    /// Increase in expected prize on a win.
    pub gain: f64,
    /// Decrease in expected prize on a loss, expressed as a positive amount.
    pub loss: f64,
    /// None when every place pays the same amount.
    pub threshold: Option<Threshold>,
}

#[derive(Debug)]
pub struct Threshold {
    /// Expected prize lost divided by expected prize gained.
    pub bubble_factor: f64,
    /// Win probability in [0, 1] that preserves the starting expected prize.
    pub break_even: f64,
}

impl Threshold {
    /// Percentage points above the 50% chip break-even probability.
    pub fn risk_premium_pp(&self) -> f64 {
        (self.break_even - 0.5) * 100.
    }
}

/// Evaluate 2 to 10 positive chip stacks. Supply nonnegative prizes in
/// descending order, highest first. Omitted trailing places pay zero.
/// Rejects nonfinite amounts, overflowing totals and extreme stack disparities.
pub fn calculate(stacks: &[f64], payouts: &[f64]) -> Result<Tournament, String> {
    let n = stacks.len();
    if !(2..=10).contains(&n) {
        return Err("expected 2 to 10 seats".into());
    }
    if stacks.iter().any(|&x| !x.is_finite() || x <= 0.) {
        return Err("starting stacks must be finite and positive".into());
    }
    if payouts.is_empty() || payouts.len() > n {
        return Err("supply at least one payout and at most one per seat".into());
    }
    if payouts.iter().any(|&x| !x.is_finite() || x < 0.) || payouts.windows(2).any(|p| p[0] < p[1])
    {
        return Err("payouts must be finite, nonnegative and nonincreasing".into());
    }
    let mut payouts = payouts.to_vec();
    payouts.resize(n, 0.);
    let players = evaluate(stacks, &payouts)?;
    Ok(Tournament { players, payouts })
}

impl Tournament {
    /// Players in input order.
    pub fn players(&self) -> &[Player] {
        &self.players
    }

    /// A positive first prize with no other paid places.
    pub fn winner_take_all(&self) -> bool {
        self.payouts[0] > 0. && self.payouts[1] == 0.
    }

    fn prize_changes(
        &self,
        effective_stack: f64,
        before: f64,
        after_win: f64,
        after_loss: f64,
    ) -> (f64, f64) {
        let floor = self.payouts[self.players.len() - 1];
        if self.payouts[1] == floor {
            // Only first pays more than the floor. Its premium scales linearly
            // with chips, including in every two-seat tournament.
            let total: f64 = self.players.iter().map(|p| p.stack).sum();
            let change = effective_stack / total * (self.payouts[0] - floor);
            (change, change)
        } else {
            (after_win - before, before - after_loss)
        }
    }

    /// Compare a win and a loss against another seat, both zero-based.
    /// Each risks the smaller stack. There are no ties or dead chips.
    /// A busted seat takes last place, including any guaranteed payout.
    pub fn all_in(&self, hero: usize, opponent: usize) -> Result<AllIn, String> {
        let n = self.players.len();
        if hero == opponent || hero >= n || opponent >= n {
            return Err("select two different seats in this tournament".into());
        }
        let before = self.players[hero].expected_prize;
        let effective_stack = self.players[hero].stack.min(self.players[opponent].stack);
        let transfer = |chips: f64| -> Result<f64, String> {
            let mut stacks: Vec<_> = self.players.iter().map(|p| p.stack).collect();
            stacks[hero] += chips;
            stacks[opponent] -= chips;
            Ok(evaluate(&stacks, &self.payouts)?[hero].expected_prize)
        };
        let after_win = transfer(effective_stack)?;
        let after_loss = transfer(-effective_stack)?;
        let floor = self.payouts[n - 1];
        let (gain, loss) = self.prize_changes(effective_stack, before, after_win, after_loss);
        let threshold = if self.payouts[0] == floor {
            None
        } else {
            if gain.min(loss) <= after_win * 1e-12 || !(gain + loss).is_normal() {
                return Err("prize changes are too small to compare reliably".into());
            }
            Some(Threshold {
                bubble_factor: loss / gain,
                break_even: loss / (gain + loss),
            })
        };
        Ok(AllIn {
            effective_stack,
            before,
            after_win,
            after_loss,
            gain,
            loss,
            threshold,
        })
    }
}

fn evaluate(stacks: &[f64], payouts: &[f64]) -> Result<Vec<Player>, String> {
    let n = stacks.len();
    let total: f64 = stacks.iter().sum();
    let pool: f64 = payouts.iter().sum();
    if !total.is_normal() || stacks.iter().any(|&s| s > 0. && s / total < 1e-12) {
        return Err("chip total is out of range or a live stack is too small".into());
    }
    if !pool.is_finite() || (pool > 0. && !pool.is_normal()) {
        return Err("prize pool is out of range".into());
    }

    let mut finish = vec![vec![0.; n]; n];
    let mut live = (1usize << n) - 1;
    if let Some(busted) = stacks.iter().position(|&s| s == 0.) {
        finish[busted][n - 1] = 1.;
        live &= !(1 << busted);
    }
    // reach[mask] sums all finish orders leaving exactly these seats in play.
    // Removing one seat always leads to a smaller mask.
    let mut reach = vec![0.; 1 << n];
    reach[live] = 1.;
    for mask in (1..=live).rev() {
        if reach[mask] == 0. {
            continue;
        }
        let place = (live.count_ones() - mask.count_ones()) as usize;
        let remaining = (0..n).filter(|i| mask & (1 << i) != 0);
        let chips: f64 = remaining.clone().map(|i| stacks[i]).sum();
        for i in remaining {
            let p = reach[mask] * (stacks[i] / chips);
            finish[i][place] += p;
            reach[mask ^ (1 << i)] += p;
        }
    }

    // Value the guaranteed prize once, so a flat payout stays exactly flat.
    let floor = payouts[n - 1];
    let players: Vec<_> = stacks
        .iter()
        .zip(finish)
        .map(|(&stack, finish)| {
            let expected_prize = floor
                + finish
                    .iter()
                    .zip(payouts)
                    .map(|(p, prize)| p * (prize - floor))
                    .sum::<f64>();
            Player {
                stack,
                finish,
                expected_prize,
                prize_share: (pool > 0.).then(|| expected_prize / pool),
            }
        })
        .collect();
    let allocated: f64 = players.iter().map(|p| p.expected_prize).sum();
    if !allocated.is_finite() || (allocated - pool).abs() > 1e-12 * pool {
        return Err("cannot conserve the prize pool at this precision".into());
    }
    Ok(players)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_stack_bubble() {
        let field = calculate(&[100.; 3], &[60., 40.]).unwrap();
        for p in field.players() {
            assert!(p.finish.iter().all(|&x| (x - 1. / 3.).abs() < 1e-12));
            assert!((p.expected_prize - 100. / 3.).abs() < 1e-12);
        }
        let risk = field.all_in(0, 1).unwrap();
        assert_eq!(risk.after_loss, 0.);
        assert!((risk.after_win - 160. / 3.).abs() < 1e-12);
        let threshold = risk.threshold.unwrap();
        assert!((threshold.bubble_factor - 5. / 3.).abs() < 1e-12);
        assert!((threshold.break_even - 0.625).abs() < 1e-12);
    }

    #[test]
    fn bust_takes_last_prize_and_flat_payouts_have_no_threshold() {
        let field = calculate(&[30., 70.], &[100., 20.]).unwrap();
        assert_eq!(field.all_in(0, 1).unwrap().after_loss, 20.);
        assert_eq!(field.all_in(1, 0).unwrap().after_loss, 52.);
        let flat = calculate(&[30., 70.], &[20., 20.]).unwrap();
        assert!(flat.all_in(0, 1).unwrap().threshold.is_none());
    }
}
