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

/// Bounds for one turn read, independent of training. [Limits] covers
/// logical heap scratch and one result, excluding the caller's line,
/// stack, allocator overhead and other retained results. Work counts
/// the same row visits as [RiverLimits], plus a comparison per physical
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

// Check, bet, up to eight raises and a response. Allow one extra level.
const DEPTH: usize = 12;

enum Scope {
    River(RiverLimits),
    Turn(TurnLimits),
}

struct Quote {
    hand: Hand,
    before: f32,
    street: f32,
    total: f32,
    actions: Vec<RiverAction>,
}

struct Work {
    remaining: usize,
    exhausted: &'static str,
}

impl Work {
    fn charge(&mut self, work: usize) -> Result<()> {
        self.remaining = self.remaining.checked_sub(work).ok_or(self.exhausted)?;
        Ok(())
    }
}

struct Query<'a> {
    check: &'a dyn Fn() -> Result<()>,
    work: Work,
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
        let q = self.price(line, player, cards, Scope::River(limits), cancel)?;
        Ok(RiverPrices {
            player,
            hand: q.hand,
            paid_before_river: q.before,
            paid_on_river: q.street,
            paid_total: q.total,
            actions: q.actions,
        })
    }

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

    fn price(
        &self,
        line: &[Step],
        player: usize,
        cards: [Card; 2],
        scope: Scope,
        cancel: &AtomicBool,
    ) -> Result<Quote> {
        let (limits, remaining, exhausted) = match scope {
            Scope::River(l) => (l.limits, l.max_work, "river query work limit reached"),
            Scope::Turn(l) => (l.limits, l.max_work, "turn query work limit reached"),
        };
        let mut work = Work {
            remaining,
            exhausted,
        };
        let check = limits.guard(cancel);
        let turn = matches!(scope, Scope::Turn(_));
        let [a, b] = self.layout.ranges().map(<[_]>::len);
        // Each active decision can retain one physical path (including
        // lock reaches) and a policy block. Include the terminal path,
        // rank comparisons and the evaluator's two short rank lists.
        let path_bytes = 5 + (a + b) * (size_of::<f64>() + size_of::<f32>());
        let street_bytes = (DEPTH + 1) * path_bytes + DEPTH * COLUMNS * a.max(b) * size_of::<f32>();
        // Turn frames stay alive across the river subtree. Allow a full
        // deck of rank comparisons and spare capacity when pushing a card.
        let bytes = if turn {
            2 * street_bytes + 52 * a.max(b) * size_of::<Ordering>() + 3
        } else {
            street_bytes + a.max(b) * size_of::<Ordering>()
        } + COLUMNS * size_of::<RiverAction>()
            + 64;
        check()?;
        work.charge(a + b)?;
        for step in line.iter().take(MAX_STEPS) {
            work.charge(
                a + b
                    + match step {
                        Step::Act { .. } => COLUMNS * a.max(b),
                        Step::Deal(_) => a * b,
                    },
            )?;
        }
        let mut path = self.replay(line, bytes, limits, &check)?;
        let invalid = if turn {
            "select a live turn decision"
        } else {
            "select a live river decision"
        };
        let NodeKind::Decision {
            player: seat,
            actions,
            own_cells,
        } = path.node()
        else {
            return Err(invalid);
        };
        if path.board.len() != if turn { 4 } else { 5 } {
            return Err(invalid);
        }
        if player != *seat {
            return Err(if turn {
                "select the acting seat at a turn decision"
            } else {
                "select the acting seat at a river decision"
            });
        }
        work.charge((a + b) * (actions.len() + 1))?;
        let mut query = Query::new(&mut path, player, cards, work, &check)?;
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
        Ok(Quote {
            hand,
            before: path.before_street[player],
            street: path.street[player],
            total: path.total[player],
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

impl<'a> Query<'a> {
    fn new(
        path: &mut Path<'_>,
        hero: usize,
        cards: [Card; 2],
        mut work: Work,
        check: &'a dyn Fn() -> Result<()>,
    ) -> Result<Self> {
        let [x, y] = cards;
        if x == y || x >= 52 || y >= 52 || path.board.contains(&x) || path.board.contains(&y) {
            return Err("select two distinct cards outside the board");
        }
        let ranges = path.trainer.layout.ranges();
        let index = ranges[hero]
            .iter()
            .position(|h| h.holds(x) && h.holds(y))
            .ok_or("hand absent from the acting range")?;
        let other = &mut path.reach[1 - hero];
        let mut compatible = 0.;
        for (hand, w) in ranges[1 - hero].iter().zip(&mut *other) {
            if ranges[hero][index].overlaps(hand) {
                *w = 0.;
            }
            compatible += *w;
        }

        // Compare each physical pair once per river, even when several
        // different turn lines lead to that card. This also serves forced
        // games that retain no individual showdown boards.
        let &[a, b, c, d, ref rest @ ..] = path.board.as_slice() else {
            return Err(INVALID);
        };
        let turn = rest.is_empty();
        if turn {
            if compatible == 0. {
                return Err("no compatible opponent at this turn decision");
            }
            work.charge(52 * other.len())?;
        }
        let mut ranks = vec![Ordering::Equal; other.len() * if turn { 52 } else { 1 }];
        for (slot, row) in ranks.chunks_exact_mut(other.len()).enumerate() {
            let river = rest.first().copied().unwrap_or(slot as Card);
            if turn && (path.board.contains(&river) || cards.contains(&river)) {
                continue;
            }
            let rank = |[x, y]: [Card; 2]| evaluate(&[x, y, a, b, c, d, river]);
            let value = rank(cards);
            for ((hand, &w), result) in ranges[1 - hero].iter().zip(&*other).zip(row) {
                check()?;
                if w > 0. && !hand.holds(river) {
                    *result = value.cmp(&rank(hand.cards));
                }
            }
        }
        Ok(Self {
            check,
            work,
            hero,
            index,
            ranks,
            compatible,
        })
    }

    // The opposing weights already exclude hero's blockers. Each surviving
    // pair has the same legal river count. Divide once after summing the
    // weighted children, without normalizing each river separately.
    fn rivers(&mut self, path: &Path<'_>, denominator: usize) -> Result<RiverValues> {
        if path.board.len() != 4 || denominator != 44 {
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

    // Both values are weighted by the incoming opposing reach. Opponent
    // branches split that reach in follow(). Maximize only after summing
    // over all compatible opponents, never separately for each holding.
    fn visit(&mut self, path: &Path<'_>, depth: usize) -> Result<RiverValues> {
        let weights = &path.reach[1 - self.hero];
        let width = weights.len() + path.reach[self.hero].len();
        (self.check)()?;
        self.work.charge(width)?;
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
                    let slot = if self.ranks.len() == weights.len() {
                        0
                    } else {
                        usize::from(*path.board.get(4).ok_or(INVALID)?)
                    };
                    let ranks = self
                        .ranks
                        .chunks_exact(weights.len())
                        .nth(slot)
                        .ok_or(INVALID)?;
                    weights
                        .iter()
                        .zip(ranks)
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
            NodeKind::Chance { denominator, .. } => return self.rivers(path, denominator),
        };
        if depth >= DEPTH {
            return Err(if path.board.len() == 4 {
                "turn decision depth exceeds query limit"
            } else {
                "river decision depth exceeds query limit"
            });
        }
        self.work.charge(width * actions.len())?;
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
