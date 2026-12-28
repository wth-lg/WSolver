//! Turn input, ledger and one remaining physical deal.
use super::{
    AtomicBool, Card, Hand, INVALID, Limits, Path, Query, Result, RiverAction, RiverValues, Scope,
    Step, Trainer,
};

/// Bounds for one turn read, independent of training. [Limits] covers
/// logical heap scratch and one result, excluding the caller's line,
/// stack, allocator overhead and other retained results. Work counts
/// the same row visits as [super::RiverLimits], plus a comparison per physical
/// opponent and river slot and both range widths per deal transition.
/// Defaults are 4 MiB, one second cooperatively checked and 32 million
/// units. Large betting trees can exceed these limits.
#[derive(Clone, Copy, Debug)]
pub struct TurnLimits {
    pub limits: Limits,
    pub max_work: usize,
}

impl Default for TurnLimits {
    fn default() -> Self {
        Self {
            limits: Limits {
                max_bytes: 4 << 20,
                ..Limits::default()
            },
            max_work: 32_000_000,
        }
    }
}

/// Turn prices use the same two continuation columns as [RiverValues].
pub type TurnValues = RiverValues;
/// Same action order and immediate payment as [RiverAction]. On a
/// successful turn read every action has values, even at zero frequency.
pub type TurnAction = RiverAction;

/// One physical turn holding, including its reach and policy source.
/// Add `paid_before_turn` for turn-relative EV or `paid_total` for
/// decision-relative EV. The cost of acting is already included.
/// A pure choice outside a lock is diagnostic. Later locks still apply.
#[derive(Debug)]
pub struct TurnPrices {
    pub player: usize,
    pub hand: Hand,
    pub paid_before_turn: f32,
    pub paid_on_turn: f32,
    pub paid_total: f32,
    /// Profile follows the measured average. Best later optimizes only
    /// when the actor gets to choose again, after summing over hidden
    /// opponents and any cards still to come at that decision.
    pub actions: Vec<TurnAction>,
}

impl Trainer {
    pub(crate) fn price_turn(
        &self,
        line: &[Step],
        player: usize,
        cards: [Card; 2],
        limits: TurnLimits,
        cancel: &AtomicBool,
    ) -> Result<TurnPrices> {
        let q = self.price(line, player, cards, Scope::Turn(limits), cancel)?;
        Ok(TurnPrices {
            player,
            hand: q.hand,
            paid_before_turn: q.before,
            paid_on_turn: q.street,
            paid_total: q.total,
            actions: q.actions,
        })
    }
}

impl Query<'_> {
    // The opposing weights already exclude hero's blockers. Each surviving
    // pair has the same legal river count. Divide once after summing the
    // weighted children, without normalizing each river separately.
    pub(super) fn rivers(&mut self, path: &Path<'_>, denominator: usize) -> Result<RiverValues> {
        // Four public cards and four private cards are already spoken for.
        if path.board.len() != 4 || denominator != 52 - 4 - 4 {
            return Err(INVALID);
        }
        let hand = &path.trainer.layout.ranges()[self.hero][self.index];
        let mut sum = RiverValues::default();
        for card in 0..52 {
            if path.board.contains(&card) || hand.holds(card) {
                continue;
            }
            (self.check)()?;
            self.work
                .charge(path.reach[0].len() + path.reach[1].len())?;
            let mut child = path.clone();
            child.advance_card(card)?;
            let v = self.visit(&child, 0)?;
            sum.profile += v.profile;
            sum.best_later += v.best_later;
            sum.profile_fallback |= v.profile_fallback;
            sum.best_later_fallback |= v.best_later_fallback;
        }
        sum.profile /= denominator as f64;
        sum.best_later /= denominator as f64;
        Ok(sum)
    }
}
