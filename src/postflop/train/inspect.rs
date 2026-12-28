//! Read the measured average of a live, unraked [CompactSession](crate::navigation::CompactSession).
//! Work off the UI thread. Queries own only their result and never advance the
//! game. Save the revision with each request and drop stale replies on advance,
//! path change or session replacement. Reopened reports have no live average.

mod path;
pub use path::price::{
    RiverAction, RiverLimits, RiverPrices, RiverValues, TurnAction, TurnLimits, TurnPrices,
    TurnValues,
};

use super::{Fixed, NodeKind, Trainer, update};
use crate::postflop::{Action, Street};
use chop_solver::cards::Card;
use path::Path;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Identifies one session and measured round. Cloning this token retains no trainer.
#[derive(Clone, Debug)]
pub struct Revision {
    pub(crate) owner: Arc<()>,
    pub(crate) iterations: u32,
}

impl Revision {
    pub fn iterations(&self) -> u32 {
        self.iterations
    }
}

impl PartialEq for Revision {
    fn eq(&self, other: &Self) -> bool {
        self.iterations == other.iterations && Arc::ptr_eq(&self.owner, &other.owner)
    }
}
impl Eq for Revision {}

/// Use an exact returned action, including its street total. Card IDs are
/// physical, in the original suits (rank × 4 + suit, clubs through spades).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Act { player: usize, action: Action },
    Deal(Card),
}

/// Independent query limits. The byte cap covers logical heap data for
/// scratch plus one result, outside the live quote. Excludes the supplied
/// path, stack, allocator overhead and any other results still retained.
/// The default covers all native widths. A query accepts at most 48 steps
/// and 16 actions per decision. The independent time limit is cooperative.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_bytes: usize,
    pub max_time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 256 * 1024,
            max_time: Duration::from_secs(1),
        }
    }
}

/// All chip amounts are before settlement. Seats are OOP, IP. Subtract
/// `street[player]` from an action's amount for the immediate payment.
#[derive(Debug)]
pub struct Position {
    pub board: Vec<Card>,
    pub pot: f32,
    pub behind: [f32; 2],
    /// Paid since the start of the solve.
    pub total: [f32; 2],
    /// Paid on this street. Resets on Deal.
    pub street: [f32; 2],
    /// Joint probability of the public actions and these exact ordered deals.
    pub probability: f64,
    pub next: Next,
}

#[derive(Debug)]
pub enum Next {
    Decision(Decision),
    /// Positive-support cards in deck order and their probabilities given
    /// the public line. Empty on a zero-probability line.
    Chance {
        street: Street,
        cards: Vec<(Card, f64)>,
    },
    Fold {
        folder: usize,
    },
    /// Includes a called all-in with unseen cards and no decisions left.
    Showdown,
}

#[derive(Debug)]
pub struct Decision {
    pub player: usize,
    actions: Vec<Action>,
    hands: Vec<Hand>,
    policy: Vec<f32>,
}

impl Decision {
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    /// Physical hands in starting range order, omitting board collisions.
    /// Each slice follows [Self::actions]. The average includes fixed rows,
    /// forced actions and the solver's uniform fallback for empty sums.
    pub fn hands(&self) -> impl ExactSizeIterator<Item = (&Hand, &[f32])> {
        self.hands
            .iter()
            .zip(self.policy.chunks_exact(self.actions.len()))
    }
}

/// Prefix weights start at each seat's weight divided by its range maximum.
/// Products and compatible masses use f64 on the frozen f32 frequencies.
#[derive(Debug)]
pub struct Hand {
    pub cards: [Card; 2],
    pub locked: bool,
    /// No positive average sum on this free multi-action row. The displayed
    /// uniform mix is the solver's fallback, even if own reach is positive.
    pub uniform_fallback: bool,
    /// Starting weight times this seat's earlier action frequencies.
    pub own_reach: f64,
    /// Sum of reached opponent weights disjoint from this hand and board.
    pub compatible_reach: f64,
    /// Probability of this hand AND the public line given a legal starting
    /// deal. A zero row is counterfactual. Divide by positive
    /// [Position::probability] for this hand's share on the line.
    pub joint_probability: f64,
}

// Native menus have at most ten sizes plus fold, call and shove. Bound
// the query independently and check each decision before allocating.
const COLUMNS: usize = 16;
const MAX_STEPS: usize = 48;

impl Limits {
    fn guard(self, cancel: &AtomicBool) -> impl Fn() -> Result<(), &'static str> {
        let start = Instant::now();
        move || {
            if cancel.load(Ordering::Relaxed) {
                Err("live inspection cancelled")
            } else if start.elapsed() >= self.max_time {
                Err("live inspection time limit reached")
            } else {
                Ok(())
            }
        }
    }
}

impl Trainer {
    fn replay(
        &self,
        line: &[Step],
        bytes: usize,
        limits: Limits,
        check: &impl Fn() -> Result<(), &'static str>,
    ) -> Result<Path<'_>, &'static str> {
        check()?;
        if line.len() > MAX_STEPS {
            return Err("live path exceeds 48 steps");
        }
        if bytes > limits.max_bytes {
            return Err("live inspection exceeds the query byte limit");
        }
        let mut path = Path::new(self);
        for &step in line {
            check()?;
            match step {
                Step::Act { player, action } => path.act(player, action)?,
                Step::Deal(card) => path.deal(card, check)?,
            }
        }
        Ok(path)
    }

    pub(crate) fn inspect(
        &self,
        line: &[Step],
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Position, &'static str> {
        let check = limits.guard(cancel);
        // At most 1,176 hands per seat. Charge both reach precisions, one
        // policy block and the hand-major output, including all choices.
        let [a, b] = self.layout.ranges().map(<[_]>::len);
        let bytes = 5 * size_of::<Card>()
            + (a + b) * (size_of::<f64>() + size_of::<f32>())
            + a.max(b) * (size_of::<Hand>() + 2 * COLUMNS * size_of::<f32>())
            + COLUMNS * size_of::<Action>()
            + 52 * size_of::<(Card, f64)>();
        let path = self.replay(line, bytes, limits, &check)?;
        let result = path.position(&check)?;
        check()?;
        Ok(result)
    }
}
