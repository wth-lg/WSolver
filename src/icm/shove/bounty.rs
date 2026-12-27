use super::{Limits, Prices, Report, Spot, Utility, train};
use crate::icm::bounty::{Future, Kind, calculate};
use std::sync::atomic::AtomicBool;

/// Net prize changes from before posting, in [shover, caller] order.
/// Ties return both posts and change neither player's value.
#[derive(Debug)]
pub struct BountyReport {
    pub kind: Kind,
    pub future: Future,
    /// Prize units per internal training unit. Zero denotes a flat game.
    /// For nonzero heads this is the largest absolute branch change.
    /// Zero heads retain ordinary ICM scaling. EVs, gains and targets
    /// are always in prize units per legal deal.
    pub scale: f64,
    /// Shover folds the opening post.
    pub fold: [f64; 2],
    /// Caller folds to the shove.
    pub steal: [f64; 2],
    /// Shover wins the showdown.
    pub win: [f64; 2],
    /// Shover loses the showdown.
    pub loss: [f64; 2],
    pub report: Report,
}

impl Spot<'_> {
    /// Train [the same push/fold game](super::solve) with [knockout awards](crate::icm::bounty).
    /// Use [Utility::Icm] with regular prizes (`&[0.]` for bounty only) and supply
    /// one whole outstanding head per seat, including idle seats. Omit banked cash.
    /// Only elimination pays cash. The champion collects both remaining heads.
    /// [Future::Proportional] estimates later receipts by chip share. With idle
    /// stacks, each gain measures one player's deviation against this profile.
    ///
    /// Zero heads use ordinary ICM. Otherwise the quote rejects unreliable
    /// transfers, including nonzero changes below the supported precision
    /// relative to the branch or game (one part in a trillion). Nonzero
    /// values and gains must also fit the normal f64 range in prize units.
    ///
    /// ```
    /// use std::sync::atomic::AtomicBool;
    /// use wsolver::icm::{bounty::{Future, Kind}, shove::{Limits, Spot, Utility}};
    /// let spot = Spot {
    ///     stacks: &[120., 80., 100.], active: [0, 1], posts: [5., 10.],
    ///     ranges: ["QQ+,AKs", "TT+,AQs+"], utility: Utility::Icm(&[120., 60.]),
    /// };
    /// let q = spot.solve_with_bounties(&[30., 20., 50.], Kind::Progressive,
    ///     Future::Proportional, Limits::default(), &AtomicBool::new(false))?;
    /// assert!((q.win[0] - 61.27272727).abs() < 1e-8);
    /// println!("EV {:?}, gains {:?}", q.report.ev, q.report.gain);
    /// # Ok::<(), String>(())
    /// ```
    pub fn solve_with_bounties(
        &self,
        heads: &[f64],
        kind: Kind,
        future: Future,
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<BountyReport, String> {
        let (report, p) = train(*self, limits, cancel, || {
            self.bounty_prices(heads, kind, future)
        })?;
        let units = |x: [f64; 2]| x.map(|v| v * p.scale);
        Ok(BountyReport {
            kind,
            future,
            scale: p.scale,
            fold: units(p.fold),
            steal: units(p.steal),
            win: units(p.win),
            loss: units(p.loss),
            report,
        })
    }

    fn bounty_prices(&self, heads: &[f64], kind: Kind, future: Future) -> Result<Prices, String> {
        let Utility::Icm(prizes) = self.utility else {
            return Err("bounties require regular ICM prizes, use [0] for bounty only".into());
        };
        if heads.len() == self.stacks.len() && heads.iter().all(|&h| h == 0.) {
            return self.prices();
        }
        let risk = self.risk()?;
        let [a, b] = self.active;
        let mut table = calculate(self.stacks, prizes, heads, kind, future)?;
        // Strip a guaranteed payout before differencing nearby regular equities.
        let floor = prizes.get(self.stacks.len() - 1).copied().unwrap_or(0.);
        if floor > 0. {
            let premiums: Vec<_> = prizes.iter().map(|p| p - floor).collect();
            table = calculate(self.stacks, &premiums, heads, kind, future)?;
        }
        let linear = prizes.get(1).copied().unwrap_or(0.) == floor;
        let total = self.stacks.iter().sum::<f64>();
        let pool = heads.iter().sum::<f64>();
        // Cash is paid only on a bust. At that point every chip outside
        // the winner's stack belongs to an idle seat.
        let idle_share = self
            .stacks
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.active.contains(i))
            .map(|(_, stack)| stack)
            .sum::<f64>()
            / total;
        let before = table.transfer(a, b, 0.)?;
        let transfer = |chips: f64| -> Result<[f64; 2], String> {
            if chips == 0. {
                return Ok([0.; 2]);
            }
            let after = table.transfer(a, b, chips)?;
            let mut changes = [0.; 2];
            for (i, seat) in self.active.into_iter().enumerate() {
                let share = [chips, -chips][i] / total;
                let prev = before[seat].regular;
                let next = &after[seat];
                let regular = if linear {
                    share * (prizes[0] - floor)
                } else {
                    next.regular - prev
                };
                if prizes[0] > floor
                    && (!regular.is_normal()
                        || regular.signum() != share.signum()
                        || (!linear && regular.abs() <= 1e-12 * prev.max(next.regular)))
                {
                    return Err("prize change is too small to price reliably".into());
                }
                // A transfer shifts the original pool by chip share. The
                // winner retains only the idle share of cash as extra EV,
                // since the rest was already in their projected receipts.
                let (swing, cash) = match future {
                    Future::ImmediateOnly => (0., next.cash),
                    Future::Proportional => {
                        let swing = share * pool;
                        let cash = next.cash * idle_share;
                        if !swing.is_normal()
                            || (idle_share > 0. && next.cash > 0. && !cash.is_normal())
                        {
                            return Err("bounty change is out of range".into());
                        }
                        (swing, cash)
                    }
                };
                let delta = regular + swing + cash;
                if [regular, swing, cash]
                    .iter()
                    .any(|&x| x != 0. && x.abs() <= 1e-12 * delta.abs())
                {
                    return Err("prize and bounty changes are too far apart to combine".into());
                }
                changes[i] = delta;
            }
            Ok(changes)
        };
        normalize([
            transfer(-self.posts[0])?,
            transfer(self.posts[1])?,
            transfer(risk)?,
            transfer(-risk)?,
        ])
    }
}

fn normalize(mut branches: [[f64; 2]; 4]) -> Result<Prices, String> {
    let scale = branches
        .iter()
        .flatten()
        .map(|x| x.abs())
        .fold(0., f64::max);
    for x in branches.iter_mut().flatten() {
        if *x != 0. {
            if !x.is_normal() || x.abs() <= 1e-12 * scale {
                return Err("bounty game changes are too far apart to price reliably".into());
            }
            *x /= scale;
        }
    }
    let [fold, steal, win, loss] = branches;
    Ok(Prices {
        fold,
        steal,
        win,
        loss,
        scale,
        check_units: true,
    })
}
