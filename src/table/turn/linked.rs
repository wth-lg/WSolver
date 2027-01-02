use super::{AtomicBool, Card, Chance, Chips, ThreadPool};
use super::{Cost, plan::Layout};
use super::{Plan, Runouts};
use crate::table::streets::{Level, Sizes};
use crate::table::{external::board::Board, streets::Street};
use std::sync::Arc;

/// A turn reached through preflop and flop play. The two players are
/// always in betting order. The board still owns all private reaches.
pub struct Linked<'a> {
    source: &'a Board,
    cards: [Card; 4],
    seats: [usize; 2],
    chips: Chips,
}

impl Board {
    /// Check whether the remaining two rounds can be solved together.
    /// No hands or public actions are expanded during this check.
    pub fn joint_turn(&self) -> Result<Linked<'_>, &'static str> {
        let cards = self
            .cards()
            .try_into()
            .map_err(|_| "Choose the fourth board card first.")?;
        let game = self.line().game();
        if game.stacks.len() > 6 {
            return Err("Joint turn study supports up to six original players.");
        }
        let root = self.tree().root();
        if root.street() != Street::Turn || root.bets().iter().any(|&b| b != 0) {
            return Err("Start at the beginning of turn betting.");
        }
        let (seats, chips) = self.live_pair()?;
        Ok(Linked {
            source: self,
            cards,
            seats,
            chips,
        })
    }
    pub(super) fn live_pair(&self) -> Result<([usize; 2], Chips), &'static str> {
        live_pair(self.line().game(), self.tree().root())
    }
}

pub(super) fn live_pair(
    game: &crate::table::Game,
    root: crate::table::streets::Node<'_>,
) -> Result<([usize; 2], Chips), &'static str> {
    let live = root.live_mask();
    if live.count_ones() != 2 {
        return Err("Exactly two players must remain in the hand, including any all-ins.");
    }
    let first = root
        .actor()
        .ok_or("Both players need chips for another bet.")?;
    let last = (live & !(1 << first)).trailing_zeros() as usize;
    let seats = [first, last];
    let paid = seats.map(|s| root.committed()[s]);
    let left = seats.map(|s| game.stacks[s] - root.committed()[s]);
    if left.contains(&0) || paid[0] != paid[1] || root.committed().iter().any(|&v| v > paid[0]) {
        return Err("Both players must cover the entire pot and have chips left.");
    }
    let pot = root
        .committed()
        .iter()
        .try_fold(0u32, |a, &b| a.checked_add(b))
        .ok_or("The pot exceeds the supported chip count.")?;
    let chips = Chips {
        pot,
        paid,
        left,
        blind: game.big_blind,
    };

    Ok((seats, chips))
}

impl Linked<'_> {
    pub fn seats(&self) -> [usize; 2] {
        self.seats
    }
    pub fn chips(&self) -> Chips {
        self.chips
    }

    /// Apply all actual earlier actions, including folds. The likelihoods
    /// are conditional on fixed earlier policies, which may be sampled.
    pub fn chance(
        &self,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Chance>, &'static str> {
        let line = self.source.line();
        let ranges: Vec<_> = (0..line.game().stacks.len())
            .map(|s| line.weights(s).unwrap())
            .collect();
        Chance::with_ranges(self.cards, self.seats, &ranges, pool, stop)
    }

    /// Set river choices by original seat number, just as for the
    /// flop and turn. Empty levels mean no further betting.
    pub fn sizes(&self, river: Vec<Level>) -> Result<Sizes, &'static str> {
        Sizes {
            turn: self.source.sizes().turn.clone(),
            river,
            ..Sizes::default()
        }
        .last_two(self.source.line().game().stacks.len(), self.seats)
    }

    /// Resolve prior card removal and betting rules before allocating
    /// strategy tables, traversal buffers or per-river matrices.
    pub fn prepare(
        &self,
        river: Vec<Level>,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Prepared>, &'static str> {
        let sizes = self.sizes(river)?;
        let Some(chance) = self.chance(pool, stop)? else {
            return Ok(None);
        };
        let layout = Layout::new(&chance, self.chips, &sizes)?;
        let cost = layout.cost(&chance);
        Ok(Some(Prepared {
            chips: self.chips,
            turn: self.source.sizes().turn.clone(),
            cards: StartingCards::New(Box::new(chance)),
            layout,
            cost,
        }))
    }

    /// Build both streets in one call. The limit covers all numeric
    /// training payloads listed by [Cost].
    pub fn plan(
        &self,
        river: Vec<Level>,
        limit: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Plan>, &'static str> {
        let Some(game) = self.prepare(river, pool, stop)? else {
            return Ok(None);
        };
        game.build(limit, pool, stop)
    }
}

/// A fully specified joint game. Reuse the exact initial distribution
/// and betting tree on which the budget was calculated.
pub struct Prepared {
    chips: Chips,
    turn: Vec<Level>,
    cards: StartingCards,
    layout: Layout,
    cost: Cost,
}

enum StartingCards {
    New(Box<Chance>),
    Shared(Arc<Runouts>),
}

impl Plan {
    /// Edit bets while keeping the initial ranges, earlier folds, hand
    /// ranks and removal matrices. Menus use the original table seats.
    /// The new budget assumes that the old policy is released before
    /// training. Use Solution::trial to train and keep both results.
    pub fn prepare_again(
        &self,
        turn: Vec<Level>,
        river: Vec<Level>,
        cache: bool,
    ) -> Result<Prepared, &'static str> {
        let chance = self.cards.chance();
        let sizes = Sizes {
            turn: turn.clone(),
            river,
            ..Sizes::default()
        }
        .last_two(chance.players, chance.seats())?;
        let layout = Layout::new(chance, self.chips, &sizes)?;
        let cost = if cache {
            layout.cached_cost(chance)?
        } else {
            layout.cost(chance)
        };
        Ok(Prepared {
            chips: self.chips,
            turn,
            cards: StartingCards::Shared(Arc::clone(&self.cards)),
            layout,
            cost,
        })
    }
}

impl Prepared {
    /// Replace only the final betting menu, in original seat order.
    /// A bad edit leaves the previous budget and betting tree intact.
    pub fn set_river(&mut self, river: Vec<Level>) -> Result<Cost, &'static str> {
        self.set_menus(self.turn.clone(), river, false)
    }

    /// Replace either or both menus while retaining the same cards,
    /// earlier actions and seat order. On failure nothing changes.
    pub fn set_menus(
        &mut self,
        turn: Vec<Level>,
        river: Vec<Level>,
        cache: bool,
    ) -> Result<Cost, &'static str> {
        let sizes = Sizes {
            turn: turn.clone(),
            river,
            ..Sizes::default()
        }
        .last_two(self.chance().players, self.chance().seats())?;
        let layout = Layout::new(self.chance(), self.chips, &sizes)?;
        let cost = if cache {
            layout.cached_cost(self.chance())?
        } else {
            layout.cost(self.chance())
        };
        self.turn = turn;
        self.layout = layout;
        self.cost = cost;
        Ok(cost)
    }

    /// Price and optionally enable a forced-river table. Calling set_river
    /// always clears this selection, including for another empty menu.
    pub fn cache_checkdown(&mut self, enabled: bool) -> Result<Cost, &'static str> {
        self.cost = if enabled {
            self.layout.cached_cost(self.chance())?
        } else {
            self.layout.cost(self.chance())
        };
        Ok(self.cost)
    }

    pub fn cost(&self) -> Cost {
        self.cost
    }
    pub fn chance(&self) -> &Chance {
        match &self.cards {
            StartingCards::New(q) => q,
            StartingCards::Shared(r) => r.chance(),
        }
    }

    pub fn build(
        self,
        limit: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Plan>, &'static str> {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(None);
        }
        if self.cost.bytes() > limit {
            return Err("This turn and river need more memory. Try fewer bet sizes or raises.");
        }
        let cards = match self.cards {
            StartingCards::Shared(r) => r,
            StartingCards::New(q) => {
                let Some(cards) = q.runouts(self.cost.matrices, pool, stop)? else {
                    return Ok(None);
                };
                Arc::new(cards)
            }
        };
        let plan = self.layout.finish(cards)?;
        if self.cost.checkdown > 0 {
            plan.cache_checkdown(self.cost.checkdown, pool, stop)
        } else {
            Ok(Some(plan))
        }
    }
}
