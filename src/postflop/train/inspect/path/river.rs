//! A single public-tree walk. Only the opponent's distribution weights
//! terminal payoffs. In particular a pure choice need not be on policy.
use super::super::{Limits, MAX_STEPS, Step};
use super::{Action, COLUMNS, Card, Hand, INVALID, NodeKind, Path, Result, Trainer, product};
use chop_solver::{eval::evaluate, tree::Kind};
use std::{cmp::Ordering, sync::atomic::AtomicBool};

/// Independent limits for one river read, outside the training estimate.
/// [Limits] covers the result and scratch across all active recursion levels.
/// Work is measured in row visits: allow a full policy block per prefix
/// action, a private pair scan per deal, and range widths per suffix node
/// and outgoing edge. A query exceeding any cap returns no partial prices.
/// Defaults are 2 MiB, one second and 8 million units. A wide or deep
/// betting tree may require a larger work budget even for one hand.
#[derive(Clone, Copy, Debug)]
pub struct RiverLimits {
    pub limits: Limits,
    pub max_work: usize,
}

impl Default for RiverLimits {
    fn default() -> Self {
        Self {
            limits: Limits {
                max_bytes: 2 << 20,
                ..Limits::default()
            },
            max_work: 8_000_000,
        }
    }
}

/// The acting hand in original range order, with payments before this
/// decision. Add `paid_before_river` to each EV for a river-start value,
/// or `paid_total` for a decision-relative value (fold then has value zero).
/// A locked hand's pure-action comparisons are diagnostic only.
#[derive(Debug)]
pub struct RiverPrices {
    pub player: usize,
    pub hand: Hand,
    pub paid_before_river: f32,
    pub paid_on_river: f32,
    pub paid_total: f32,
    /// All legal choices in inspection order, including unplayed actions.
    pub actions: Vec<RiverAction>,
}

/// One legal action and its measured frequency for this hand. The action
/// amount is the resulting street total, including any chips already in.
#[derive(Debug)]
pub struct RiverAction {
    pub action: Action,
    /// Additional chips paid now, already accounted for in the EVs.
    pub payment: f32,
    pub frequency: f32,
    /// None without compatible opponent reach. If only own reach is
    /// zero, prices are available but counterfactual.
    pub values: Option<RiverValues>,
}

/// Conditional net chips from solve start, with f64 arithmetic on the
/// frozen f32 frequencies. Each loss is the best value in that column
/// minus this choice. The opponent keeps the same average in both columns.
/// Fallback flags describe play after this choice. To check a preceding
/// action's source, inspect that decision's [Hand] on the same revision.
#[derive(Clone, Copy, Debug, Default)]
pub struct RiverValues {
    /// Both players continue with the live average.
    pub profile: f64,
    pub profile_loss: f64,
    /// The actor maximizes at later unlocked decisions only.
    pub best_later: f64,
    pub best_later_loss: f64,
    /// A positive-weight continuation used an untrained uniform row.
    /// For the current frequency see [Hand::uniform_fallback] instead.
    pub profile_fallback: bool,
    /// A uniform fallback contributed under the best continuation
    /// (first maximizing action in case of a tie).
    pub best_later_fallback: bool,
}

// Check, bet, up to eight raises and a response. Allow one extra level.
const DEPTH: usize = 12;

struct Query<'a> {
    check: &'a dyn Fn() -> Result<()>,
    remaining: usize,
    hero: usize,
    index: usize,
    ranks: Vec<Ordering>,
    compatible: f64,
}

impl Trainer {
    pub(crate) fn price_river(
        &self,
        line: &[Step],
        player: usize,
        cards: [Card; 2],
        limits: RiverLimits,
        cancel: &AtomicBool,
    ) -> Result<RiverPrices> {
        let check = limits.limits.guard(cancel);
        let [a, b] = self.layout.ranges().map(<[_]>::len);
        // Each active decision can retain one physical path (including
        // lock reaches) and a policy block. Include the terminal path,
        // rank comparisons and the evaluator's two short rank lists.
        let path_bytes = 5 + (a + b) * (size_of::<f64>() + size_of::<f32>());
        let bytes = (DEPTH + 1) * path_bytes
            + DEPTH * COLUMNS * a.max(b) * size_of::<f32>()
            + COLUMNS * size_of::<RiverAction>()
            + a.max(b) * size_of::<Ordering>()
            + 64;
        check()?;
        let mut remaining = limits.max_work;
        charge(&mut remaining, a + b)?;
        for step in line.iter().take(MAX_STEPS) {
            charge(
                &mut remaining,
                a + b
                    + match step {
                        Step::Act { .. } => COLUMNS * a.max(b),
                        Step::Deal(_) => a * b,
                    },
            )?;
        }
        let mut path = self.replay(line, bytes, limits.limits, &check)?;
        let NodeKind::Decision {
            player: seat,
            actions,
            own_cells,
        } = path.node()
        else {
            return Err("select a live river decision");
        };
        if player != *seat {
            return Err("select the acting seat at a river decision");
        }
        charge(&mut remaining, (a + b) * (actions.len() + 1))?;
        let mut query = Query::new(&mut path, player, cards, remaining, &check)?;
        let compatible = query.compatible;
        let range = self.layout.ranges()[player];
        let policy = path.policy(player, actions.len(), *own_cells)?;
        let (locked, uniform_fallback) = path.source(player, query.index, *own_cells);
        let own_reach = path.reach[player][query.index];
        let hand = Hand {
            cards: range[query.index].cards,
            locked,
            uniform_fallback,
            own_reach,
            compatible_reach: compatible,
            joint_probability: product(product(own_reach, compatible)?, 1. / path.denominator)?,
        };
        let mut prices = Vec::with_capacity(actions.len());
        for (column, branch) in actions.iter().enumerate() {
            let values = if compatible == 0. {
                None
            } else if branch.action.kind == Kind::Fold {
                // A fold costs exactly what was paid. Weighting and then
                // dividing by reach can round that known amount.
                Some(RiverValues::settled(0. - f64::from(path.total[player])))
            } else {
                let mut child = path.clone();
                child.follow(player, actions, *own_cells, column, &policy)?;
                let mut values = query.visit(&child, 1)?;
                values.profile /= compatible;
                values.best_later /= compatible;
                Some(values)
            };
            prices.push(RiverAction {
                action: branch.action,
                payment: branch.action.amount - path.street[player],
                frequency: policy[column * range.len() + path.row(player, query.index)],
                values,
            });
        }
        let best = prices
            .iter()
            .filter_map(|a| a.values)
            .fold([f64::NEG_INFINITY; 2], |[p, b], v| {
                [p.max(v.profile), b.max(v.best_later)]
            });
        for v in prices.iter_mut().filter_map(|a| a.values.as_mut()) {
            v.profile_loss = best[0] - v.profile;
            v.best_later_loss = best[1] - v.best_later;
        }
        check()?;
        Ok(RiverPrices {
            player,
            hand,
            paid_before_river: path.before_street[player],
            paid_on_river: path.street[player],
            paid_total: path.total[player],
            actions: prices,
        })
    }
}

impl RiverValues {
    fn settled(value: f64) -> Self {
        Self {
            profile: value,
            best_later: value,
            ..Default::default()
        }
    }
}

fn charge(remaining: &mut usize, work: usize) -> Result<()> {
    *remaining = remaining
        .checked_sub(work)
        .ok_or("river query work limit reached")?;
    Ok(())
}

impl<'a> Query<'a> {
    // A single pass over physical holdings works even in forced games
    // without a retained showdown plan for this particular river.
    fn new(
        path: &mut Path<'_>,
        hero: usize,
        cards: [Card; 2],
        remaining: usize,
        check: &'a dyn Fn() -> Result<()>,
    ) -> Result<Self> {
        let [a, b, c, d, e] = *path.board.as_slice() else {
            return Err("select a live river decision");
        };
        let [x, y] = cards;
        if x == y || x >= 52 || y >= 52 || path.board.contains(&x) || path.board.contains(&y) {
            return Err("select two distinct cards outside the board");
        }
        let ranges = path.trainer.layout.ranges();
        let index = ranges[hero]
            .iter()
            .position(|h| h.holds(x) && h.holds(y))
            .ok_or("hand absent from the acting range")?;
        let rank = |[x, y]: [Card; 2]| evaluate(&[x, y, a, b, c, d, e]);
        let value = rank(cards);
        let other = &mut path.reach[1 - hero];
        let mut ranks = Vec::with_capacity(other.len());
        let mut compatible = 0.;
        for (hand, w) in ranges[1 - hero].iter().zip(other) {
            check()?;
            if ranges[hero][index].overlaps(hand) {
                *w = 0.;
            }
            compatible += *w;
            ranks.push(if *w > 0. {
                value.cmp(&rank(hand.cards))
            } else {
                Ordering::Equal
            });
        }
        Ok(Self {
            check,
            remaining,
            hero,
            index,
            ranks,
            compatible,
        })
    }

    // Both values are weighted by the incoming opposing reach. Opponent
    // branches split that reach in follow(). Maximize only after summing
    // over all compatible opponents, never separately for each holding.
    fn visit(&mut self, path: &Path<'_>, depth: usize) -> Result<RiverValues> {
        let weights = &path.reach[1 - self.hero];
        let width = weights.len() + path.reach[self.hero].len();
        (self.check)()?;
        charge(&mut self.remaining, width)?;
        if !weights.iter().any(|&w| w > 0.) {
            return Ok(RiverValues::default());
        }
        let (seat, actions, cells) = match *path.node() {
            NodeKind::Decision {
                player,
                ref actions,
                own_cells,
            } => (player, actions, own_cells),
            NodeKind::Fold { total, .. } | NodeKind::Showdown { total } => {
                let win = f64::from(path.trainer.layout.tree().spot().pot)
                    + f64::from(total[1 - self.hero]);
                let loss = -f64::from(total[self.hero]);
                let value = if let NodeKind::Fold { folder, .. } = *path.node() {
                    weights.iter().sum::<f64>() * if folder == self.hero { loss } else { win }
                } else {
                    weights
                        .iter()
                        .zip(&self.ranks)
                        .map(|(w, rank)| {
                            w * match rank {
                                Ordering::Greater => win,
                                Ordering::Less => loss,
                                Ordering::Equal => (win + loss) * 0.5,
                            }
                        })
                        .sum()
                };
                return Ok(RiverValues::settled(value));
            }
            NodeKind::Chance { .. } => return Err(INVALID),
        };
        if depth >= DEPTH {
            return Err("river decision depth exceeds query limit");
        }
        charge(&mut self.remaining, width * actions.len())?;
        let policy = path.policy(seat, actions.len(), cells)?;
        let own = seat == self.hero;
        let (locked, fallback) = if own {
            path.source(seat, self.index, cells)
        } else {
            (
                false,
                weights
                    .iter()
                    .enumerate()
                    .any(|(i, &w)| w > 0. && path.source(seat, i, cells).1),
            )
        };
        let optimize = own && !locked;
        let mut out = RiverValues {
            profile_fallback: fallback,
            best_later_fallback: !own && fallback,
            best_later: if optimize { f64::NEG_INFINITY } else { 0. },
            ..Default::default()
        };
        for column in 0..actions.len() {
            let mut child = path.clone();
            child.follow(seat, actions, cells, column, &policy)?;
            let v = self.visit(&child, depth + 1)?;
            let p = if own {
                f64::from(policy[column * path.reach[seat].len() + path.row(seat, self.index)])
            } else {
                1.
            };
            out.profile += p * v.profile;
            out.profile_fallback |= p > 0. && v.profile_fallback;
            if !optimize {
                out.best_later += p * v.best_later;
                out.best_later_fallback |= p > 0. && v.best_later_fallback;
            } else if v.best_later > out.best_later {
                out.best_later = v.best_later;
                out.best_later_fallback = v.best_later_fallback;
            }
        }
        Ok(out)
    }
}
