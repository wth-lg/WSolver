use super::{Prepared, Rows, Utility, measure};
use crate::icm::postflop::{Cache, Cost, Limits, Table};
use crate::pot_limit::Node;
use std::{cmp::Ordering, sync::atomic::AtomicBool};

/// A prepared Omaha game with one reusable set of regular tournament prices.
/// The ledger and betting tree stay bound for the evaluator's lifetime.
/// Idle stacks affect ICM but supply no cards or betting actions.
pub struct PrizeEvaluator<'a> {
    pub(super) game: &'a Prepared<'a>,
    cache: Cache<'a>,
    scale: PrizeScale,
}

#[derive(Clone, Copy, Debug)]
pub struct PrizeEstimate {
    /// One-time terminal pricing and its independent limits.
    pub cache: Cost,
    /// Prepared layout, cache construction and one evaluation in combined work units.
    pub work: u64,
    /// Conservative sum of profile and cache construction budgets, including
    /// worker stacks. Excludes borrowed tree, deals, ledger and runtime overhead.
    pub total_bytes: usize,
}

/// Signed changes in expected prize from before the hand, in payout units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrizeValue {
    /// Both players follow the given strategy.
    pub change: f64,
    /// This seat plays a legal best response to the other player's strategy.
    pub best_response_change: f64,
    /// Extra expected prize from switching to that response.
    pub gain: f64,
}

/// A fixed profile and its two separate best responses. Idle players'
/// prize equities can change, so the active pair can gain or lose together.
#[derive(Debug, PartialEq)]
pub struct PrizeReport {
    /// OOP then IP. Each gain is a separate unilateral deviation respecting any locks.
    pub seats: [PrizeValue; 2],
    data: Rows,
}

#[derive(Debug, PartialEq)]
pub struct PrizeHand<'a> {
    /// Product of this seat's earlier action probabilities.
    pub own_reach: f64,
    /// Chance and opponent mass. Tiny masses can round to zero.
    pub counterfactual_reach: f64,
    /// Conditional change from before the hand for each legal action followed
    /// by profile play. None only if the opponent and chance give no support.
    pub action_change: Option<&'a [f64]>,
    /// First optimal action under the locks. None at a locked row or without support.
    pub best_response: Option<usize>,
}

impl PrizeHand<'_> {
    /// Joint probability of this line, acting hand and visible board.
    pub fn reach(&self) -> f64 {
        self.own_reach * self.counterfactual_reach
    }
}

impl PrizeReport {
    pub(super) fn new(data: Rows, values: [super::Value; 2]) -> Self {
        Self {
            seats: values.map(|v| PrizeValue {
                change: v.ev,
                best_response_change: v.best_response_ev,
                gain: v.gain,
            }),
            data,
        }
    }

    /// Use the global row index from this evaluator's [Prepared] layout.
    pub fn row(&self, index: usize) -> Option<PrizeHand<'_>> {
        let h = super::hand(&self.data.rows, &self.data.values, index)?;
        Some(PrizeHand {
            own_reach: h.own_reach,
            counterfactual_reach: h.counterfactual_reach,
            action_change: h.action_ev,
            best_response: h.best_response,
        })
    }
}

impl Prepared<'_> {
    /// Price every distinct terminal once. The pot and both stacks behind
    /// must match the ledger. Limits apply to the cache in addition to the
    /// layout's existing evaluation budget. Cancellation returns Ok(None).
    ///
    /// IP bets the pot with both hands. OOP wins 40% of calls. Calling earns
    /// four chip ticks over folding but costs about 2.36 in expected prize.
    ///
    /// ```
    /// use wsolver::{equity::omaha::{deals, postflop::{Betting, Prepared}},
    ///     icm::postflop::Table, pot_limit::{Action, Game, Round, Street}};
    /// let stop = false.into();
    /// let hands = ["JsAhAc3d", "9s8s4c5c:0.6,8h8d6c5c:0.4"];
    /// let deals = deals::exact("AsKsQs7s2d", hands, Default::default(), &stop)?.unwrap();
    /// let mut river = Round::default();
    /// river.open[1].percent.push(100);
    /// let betting = Betting::new(&Game {
    ///     start: Street::River, pot: 20, stacks: [30, 30], min_bet: 1,
    ///     flop: Round::default(), turn: Round::default(), river,
    /// }, 16)?;
    /// let game = Prepared::new(&betting, &deals, Default::default(), &stop)?.unwrap();
    /// let mut policy = game.uniform();
    /// let ip = game.tree().root().play(0, Action::Check)?;
    /// for row in game.rows(ip.index()).unwrap() {
    ///     policy[row.cells].copy_from_slice(&[0., 1.]);
    /// }
    /// let reply = ip.play(1, Action::Bet(20))?;
    /// let row = game.rows(reply.index()).unwrap().next().unwrap();
    /// let table = Table::new(&[40, 40, 20], &[10, 10, 0], &[60., 40.])?;
    /// let prices = game.prizes(&table, Default::default(), &stop)?.unwrap();
    /// let report = prices.evaluate(&policy, &stop)?.unwrap();
    /// let hand = report.row(row.index).unwrap();
    /// assert_eq!(hand.best_response, Some(0)); // Fold
    /// let actions = hand.action_change.unwrap();
    /// assert!((actions[1] - actions[0] + 106. / 45.).abs() < 1e-12);
    ///
    /// // Now let both players adapt and inspect the measured average.
    /// let trained = prices.train_alternating(Default::default(), &stop, |_| {})?.unwrap();
    /// assert_eq!(trained.report, prices.evaluate(&trained.strategy, &stop)?.unwrap());
    /// assert!(trained.strategy[row.cells][1] < 0.01); // OOP rarely calls
    /// # Ok::<(), String>(())
    /// ```
    pub fn prizes<'a>(
        &'a self,
        table: &'a Table,
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Option<PrizeEvaluator<'a>>, String> {
        let Some(cache) = table.cache(self.tree(), limits, cancel)? else {
            return Ok(None);
        };
        // Normalize the pool by a power of two before multiplying by 2^512 reach.
        let pool: f64 = table.baseline().iter().map(|p| p.expected_prize).sum();
        let unit = if pool == 0. {
            1.
        } else {
            2f64.powi(pool.log2().floor() as i32)
        };
        Ok(Some(PrizeEvaluator {
            game: self,
            cache,
            scale: PrizeScale { unit },
        }))
    }
}

impl<'a> PrizeEvaluator<'a> {
    pub(in super::super) fn into_cache(self) -> (Cache<'a>, PrizeScale) {
        (self.cache, self.scale)
    }

    /// Check the exact layout and ledger before reusing this evaluator with a
    /// saved policy. Equal cell counts alone do not identify a betting game.
    pub fn matches(&self, game: &Prepared<'_>, table: &Table) -> bool {
        std::ptr::eq(self.game, game) && self.cache.matches(table, game.tree())
    }

    pub(super) fn retained_bytes(&self) -> usize {
        self.cache.cost().retained_bytes + size_of::<Self>() - size_of::<Cache>()
    }

    pub fn estimate(&self) -> PrizeEstimate {
        let stats = self.game.stats();
        let cache = self.cache.cost();
        PrizeEstimate {
            cache,
            work: stats.work + cache.work,
            total_bytes: stats.total_bytes + cache.total_bytes + size_of::<Self>()
                - size_of::<Cache>(),
        }
    }

    /// Evaluate another strategy in the same [Prepared::evaluate] cell order.
    /// Each response sees only the acting hand, betting line and exposed board.
    /// Cancellation returns Ok(None). Nonzero terminal changes and weighted
    /// products must remain normal after binary scaling by the prize pool.
    /// Returned changes must fit in f64 payout units.
    pub fn evaluate(
        &self,
        policy: &[f64],
        cancel: &AtomicBool,
    ) -> Result<Option<PrizeReport>, String> {
        let Some((data, values)) = measure(self.game, policy, cancel, self)? else {
            return Ok(None);
        };
        Ok(Some(PrizeReport::new(data, values)))
    }
}

impl Utility for &PrizeEvaluator<'_> {
    fn payoff(self, node: Node<'_>, order: Ordering, seat: usize) -> Result<f64, &'static str> {
        let change = self
            .cache
            .get(node.index(), order)
            .ok_or("Missing terminal price.")?[seat]
            .change;
        self.scale.normalize(change)
    }

    fn weight(self, value: f64, reach: f64) -> Result<f64, &'static str> {
        self.scale.weight(value, reach)
    }

    fn gain(self, own: f64, prob: f64, delta: f64) -> Result<f64, &'static str> {
        // Multiply the scaled difference first. Two tiny probabilities alone
        // can underflow even when the gain is representable.
        self.weight(self.weight(delta, prob)?, own)
    }

    fn amount(self, value: f64, mass: f64) -> Result<f64, &'static str> {
        self.scale.amount(value, mass)
    }
}

// Keep the same binary scale for terminal expectations during replay.
#[derive(Clone, Copy)]
pub(in super::super) struct PrizeScale {
    unit: f64,
}

impl PrizeScale {
    pub(in super::super) fn normalize(self, change: f64) -> Result<f64, &'static str> {
        let scaled = change / self.unit;
        if change != 0. && !scaled.is_normal() {
            return Err(
                "A change is too small relative to the prize pool. Use a less extreme prize ladder.",
            );
        }
        Ok(scaled)
    }

    pub(in super::super) fn weight(self, value: f64, reach: f64) -> Result<f64, &'static str> {
        let weighted = value * reach;
        if !weighted.is_normal() && value != 0. && reach != 0. {
            return Err(
                "A weighted prize is too small. Use less extreme deal or strategy weights.",
            );
        }
        Ok(weighted)
    }

    pub(in super::super) fn amount(self, value: f64, mass: f64) -> Result<f64, &'static str> {
        // Divide by the scaled denominator when dividing by reach first
        // could lose a small change on a large ladder.
        let amount = if mass >= 1. && self.unit > 1. {
            value / (mass / self.unit)
        } else {
            value / mass * self.unit
        };
        if !amount.is_finite() || (value != 0. && amount == 0.) {
            return Err("Rescale prizes or strategy weights to represent this prize change.");
        }
        Ok(amount)
    }
}
