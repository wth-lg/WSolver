use super::{Grouped, Groups, Limits, Payoffs, Plan, Report};
use crate::table::train::{PrizeOptions, TournamentField, prizes::Prizes, streets::Entry};
use std::sync::atomic::{AtomicBool, Ordering};

/// Exact ICM on this finite game. For [Plan::solve_field], baseline and
/// terminal deltas include outside players after all dealt seats. Only the
/// dealt seats have strategies and unilateral gains in `changes`.
#[derive(Debug, PartialEq)]
pub struct PrizeReport {
    /// Gross expected payout per seat before posting blinds or antes.
    pub baseline: Vec<f64>,
    /// EVs, best response EVs and conditional action values are changes
    /// from baseline. Gains are improvements over this profile. All use
    /// payout units. Rows have the same indices as the original [Plan].
    pub changes: Report,
    /// Requested mean unilateral gain threshold in payout units.
    pub target_prize: Option<f64>,
    // Keep lookup independent of the plan and the editable public results.
    seats: usize,
    leaves: Vec<u32>,
    orders: Vec<u32>,
    values: Vec<f64>,
}

impl PrizeReport {
    /// Unweighted changes in expected prize for one terminal and scenario,
    /// in seat order. Returns None at decisions and for invalid indices.
    /// Average these deltas using chance and all observed action reaches.
    pub fn net(&self, node: usize, scenario: usize) -> Option<&[f64]> {
        let base = *self.leaves.get(node)?;
        if base == u32::MAX {
            return None;
        }
        let n = self.seats;
        let first = (base as usize + *self.orders.get(scenario)? as usize) * n;
        Some(&self.values[first..first + n])
    }
}

enum Ladder<'a> {
    Table(&'a [f64]),
    Field(&'a TournamentField),
}

impl Plan<'_> {
    /// Train the same finite game as [Plan::solve] in expected prize units.
    /// Supply nonnegative, nonincreasing payouts up to 1e300, omitting trailing
    /// zeros if desired. A positive spread per chip must be normal.
    /// Simultaneous busts rank by starting stack before posting.
    /// Equal starting stacks split those places. Survivors compete by ICM.
    /// No outside stacks, rake, bounties or multiplayer convergence guarantee.
    ///
    /// The solve budget also covers the owned terminal cache, indexes, sorting
    /// and ICM scratch. Charge one seats × 2^seats pass per leaf/order plus
    /// the baseline and sorting against the same 500 million work limit.
    /// Cancellation returns Ok(None). An in-progress index sort may finish.
    pub fn solve_prizes(
        &self,
        payouts: &[f64],
        options: PrizeOptions,
        cancel: &AtomicBool,
    ) -> Result<Option<PrizeReport>, String> {
        self.prizes(Ladder::Table(payouts), options, None, cancel)
    }

    /// Single-table [Self::solve_prizes] with the grouping and numerical
    /// caveats of [Self::solve_grouped]. The budget includes the full input
    /// order map for [PrizeReport::net]. Multiplayer convergence is not guaranteed.
    pub fn solve_prizes_grouped(
        &self,
        payouts: &[f64],
        options: PrizeOptions,
        cancel: &AtomicBool,
    ) -> Result<Option<Grouped<PrizeReport>>, String> {
        let mut groups = Groups::default();
        let result = self.prizes(Ladder::Table(payouts), options, Some(&mut groups), cancel)?;
        Ok(result.map(|report| Grouped {
            stats: groups.stats,
            report,
        }))
    }

    /// Train for expected prizes in an explicit [TournamentField]. Table
    /// stacks must match in seat order before posts, including folded seats.
    /// Outside players keep their chips. They receive no cards or actions.
    /// Each terminal uses the same bust order and survivor ICM as
    /// [TournamentField::settle_street]. On a ladder of ones and zeros,
    /// changes are in expected tickets, gains in qualification probability.
    ///
    /// The supplied scenarios condition all decisions, even preflop. Gains
    /// average over dealt seats only. Even two active seats can have a
    /// nonconstant prize sum. A low gain does not certify equilibrium.
    ///
    /// Limits and cancellation follow [Self::solve_prizes]. Each cached
    /// outcome and the baseline cost `players * 2^players` work units.
    /// The cache holds one f64 per field player per leaf and rank order.
    /// Pricing is serial before training. Only table seats need workers.
    pub fn solve_field(
        &self,
        field: &TournamentField,
        options: PrizeOptions,
        cancel: &AtomicBool,
    ) -> Result<Option<PrizeReport>, String> {
        self.prizes(Ladder::Field(field), options, None, cancel)
    }

    /// [Self::solve_field] with the same grouping and rounding considerations
    /// as [Self::solve_grouped]. Terminal lookup keeps every original scenario.
    pub fn solve_field_grouped(
        &self,
        field: &TournamentField,
        options: PrizeOptions,
        cancel: &AtomicBool,
    ) -> Result<Option<Grouped<PrizeReport>>, String> {
        let mut groups = Groups::default();
        let result = self.prizes(Ladder::Field(field), options, Some(&mut groups), cancel)?;
        Ok(result.map(|report| Grouped {
            stats: groups.stats,
            report,
        }))
    }

    fn prizes(
        &self,
        ladder: Ladder<'_>,
        options: PrizeOptions,
        mut groups: Option<&mut Groups>,
        cancel: &AtomicBool,
    ) -> Result<Option<PrizeReport>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let stacks = &self.tree.stacks;
        let local;
        let prices = match ladder {
            Ladder::Table(payouts) => {
                local = Prizes::new(stacks, payouts)?;
                &local
            }
            Ladder::Field(field) => {
                field.check_table(stacks)?;
                &field.prices
            }
        };
        if prices.spread() > 0.
            && prices.spread() / prices.stacks.iter().map(|&v| v as f64).sum::<f64>()
                < f64::MIN_POSITIVE
        {
            return Err("Rescale payouts so the prize spread per chip is a normal number.".into());
        }
        let limits = Limits {
            threads: options.threads,
            max_iterations: options.max_iterations,
            target: options.target_prize,
            max_memory_mb: options.max_memory_mb,
        };
        let seats = stacks.len() as u128;
        let field = prices.stacks.len() as u128;
        let count = self.stats.payoffs as u128;
        let indexes = self.nodes.len() as u128 + self.order.len() as u128;
        let work = (count + 1) * field * (1 << field)
            + count * seats * (count.next_power_of_two().ilog2() as u128 + 2)
            + indexes;
        // One index per payoff while sorting, then one per node and world
        // in the report. The 16 KiB scratch includes a single subset DP
        // (at most 1024 doubles), finish matrix and small field vectors.
        let bytes = (count + indexes) * size_of::<u32>() as u128
            + count * field * size_of::<f64>() as u128
            + 16 * 1024;
        let Some(schedule) = self.prepare(limits, work, bytes, groups.as_deref_mut(), cancel)?
        else {
            return Ok(None);
        };

        let Some((mut values, unit)) = self.price_cache(prices, cancel)? else {
            return Ok(None);
        };
        let payoffs = Payoffs {
            plan: self,
            groups: groups.as_deref(),
            prizes: &values,
            stride: field as usize,
            unit,
        };
        let Some(changes) = schedule.train(payoffs, limits, cancel)? else {
            return Ok(None);
        };
        for chunk in values.chunks_mut(4096) {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            for v in chunk {
                *v *= unit;
            }
        }
        // Plan construction limits the whole net array to 256 MiB,
        // so every valid leaf offset fits below the u32 sentinel.
        let leaves = self
            .nodes
            .iter()
            .map(|entry| match entry {
                Entry::Leaf(base) => *base as u32,
                Entry::Decision(_) => u32::MAX,
            })
            .collect();
        let report = PrizeReport {
            baseline: prices.baseline(),
            changes,
            target_prize: options.target_prize,
            seats: field as usize,
            leaves,
            orders: self.order.clone(),
            values,
        };
        Ok((!cancel.load(Ordering::Relaxed)).then_some(report))
    }
    fn price_cache(
        &self,
        prices: &Prizes,
        cancel: &AtomicBool,
    ) -> Result<Option<(Vec<f64>, f64)>, String> {
        let n = self.tree.stacks.len();
        let field = prices.stacks.len();
        let mut values = vec![0.; self.stats.payoffs * field];
        let unit = if let Some(rate) = prices.rate() {
            // Keep the exact chip trajectory when only first pays above
            // the floor. Flat ladders leave every utility exactly zero.
            if rate > 0. {
                for (out, row) in values.chunks_mut(field).zip(self.net.chunks(n)) {
                    if cancel.load(Ordering::Relaxed) {
                        return Ok(None);
                    }
                    for (v, &net) in out.iter_mut().zip(row) {
                        *v = net as f64;
                    }
                }
                rate
            } else {
                1.
            }
        } else {
            // Distinct leaves and rank orders can settle to identical stacks.
            // Sort indices only, reuse one valuation for each equal run.
            let chips = |&i: &u32| &self.net[i as usize * n..][..n];
            let mut ids: Vec<_> = (0..self.stats.payoffs as u32).collect();
            ids.sort_unstable_by_key(chips);
            // A binary scale based on the spread above the floor preserves
            // small differences and keeps scaled regret updates finite.
            let unit = 2f64.powi(prices.spread().log2().floor() as i32);
            for group in ids.chunk_by(|a, b| chips(a) == chips(b)) {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                let delta = prices.changes(chips(&group[0]))?;
                for &i in group {
                    let out = &mut values[i as usize * field..][..field];
                    for (v, d) in out.iter_mut().zip(delta) {
                        *v = d / unit;
                    }
                }
            }
            unit
        };
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        Ok(Some((values, unit)))
    }
}

#[cfg(test)]
#[test]
fn equal_busts_split_second_place_before_averaging() -> Result<(), String> {
    use crate::table::{
        Action::Call,
        Game,
        deals::streets::exact,
        streets::{Postflop, Tree},
    };
    let flag = AtomicBool::new(false);
    let game = Game {
        stacks: vec![2; 3],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![],
        allow_limps: true,
    };
    let tree = Tree::new(&game, &Postflop::default(), 20)?;
    let deals = exact(&["AcAh", "KcKs", "9s9c"], &[("2c3d4h7s8s", 1.)], 1, &flag)?.unwrap();
    let plan = Plan::new(&tree, &deals, 1, 8, &flag)?.unwrap();
    let options = PrizeOptions {
        threads: 1,
        max_iterations: 1,
        ..Default::default()
    };
    let result = plan.solve_prizes(&[60., 40.], options, &flag)?.unwrap();
    let leaf = tree.replay(&[(0, Call), (1, Call)])?;
    let net = result.net(leaf.index(), 0).unwrap();
    for ((b, v), gross) in result.baseline.iter().zip(net).zip([60., 20., 20.]) {
        assert!((b + v - gross).abs() < 1e-10);
    }
    // Uniform first round. The button's tournament equity rises on a fold, too.
    let values = result.changes.row(0).unwrap().action_ev.unwrap();
    assert!((values[0] - 8.).abs() < 1e-10 && (values[1] - 25.).abs() < 1e-10);
    // Two tickets, one outside stack. If all call, only two players
    // survive. If the small blind folds, the button has 5 of 8 chips
    // and qualifies with probability (5/8) * (1 + 1/7 + 2/6).
    let field = TournamentField::new(&game.stacks, &[2], &[1., 1.])?;
    let tickets = plan.solve_field(&field, options, &flag)?.unwrap();
    assert_eq!(tickets.changes.seats.len(), 3);
    let net = tickets.net(leaf.index(), 0).unwrap();
    assert_eq!(net.len(), 4);
    for (v, expected) in net.iter().zip([0.5, -0.5, -0.5, 0.5]) {
        assert!((v - expected).abs() < 1e-12);
    }
    let call = tickets.changes.row(0).unwrap().action_ev.unwrap()[1];
    assert!((call - 155. / 336.).abs() < 1e-12);
    Ok(())
}
