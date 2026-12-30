//! Conditional action frequencies across the next deal. Earlier actions
//! stay fixed. The optional continuation follows the original strategy.
mod groups;
use super::{
    Board, Card, HandFilter, Profile, QueryCost, Storage, check, mass::Pool, outcomes::Population,
    profile::Support, sweep::Sweep,
};
pub use groups::StreetGroup;
use std::sync::atomic::AtomicBool;

/// A decision on the following street. Each vector
/// of rates uses the legal action order at this node.
#[derive(Debug)]
pub struct StreetReport {
    pub visible: Board,
    pub cost: QueryCost,
    pub seat: usize,
    /// Probability of the full betting line given the cards already visible,
    /// integrating any actions on the next street over its possible cards.
    pub reach: Option<f64>,
    /// Action frequencies given the line, marginalized over the next card.
    pub rates: Option<Vec<f64>>,
    /// Average net ticks from the study start. Only present for priced
    /// reports with positive probability.
    pub net: Option<[f64; 3]>,
    /// Feasible cards, including those ruled out by earlier bets.
    pub rows: Vec<StreetCard>,
}

#[derive(Debug)]
pub struct StreetCard {
    pub card: Card,
    /// Probability given the starting hands, observer and public board,
    /// before conditioning on any of the bets.
    pub prior_probability: f64,
    /// Probability of the whole betting line given this card.
    pub reach: f64,
    /// None if the entire line is unplayed. Zero if only this card's
    /// compatible deals are absent from the strategy on this line.
    pub probability: Option<f64>,
    /// Frequencies for the hands reaching this decision on this card.
    pub rates: Option<Vec<f64>>,
    /// Average net ticks from the study start. Only present for priced
    /// reports with positive probability.
    pub net: Option<[f64; 3]>,
}

#[derive(Clone, Default)]
struct Sample {
    prior: f64,
    mass: f64,
    actions: [f64; 7],
    net: [f64; 3],
}

fn rates(actions: &[f64], mass: f64) -> Option<Vec<f64>> {
    (mass > 0.).then(|| actions.iter().map(|x| x / mass).collect())
}

impl<T: Storage> Profile<T> {
    /// Estimate the retained game, card results and private workers for
    /// [Self::next_actions] or [Self::filtered_actions]. A single worker
    /// runs on the caller's stack.
    pub fn street_cost(
        &self,
        node: usize,
        board: &[Card],
        workers: usize,
        memory_mib: usize,
    ) -> Result<QueryCost, String> {
        self.action_budget(node, board, workers, memory_mib, false)
    }

    /// Memory and worker allowance for [Self::priced_actions], including
    /// one serial continuation workspace per concurrently evaluated card.
    pub fn priced_street_cost(
        &self,
        node: usize,
        board: &[Card],
        workers: usize,
        memory_mib: usize,
    ) -> Result<QueryCost, String> {
        self.action_budget(node, board, workers, memory_mib, true)
    }
    fn action_budget(
        &self,
        node: usize,
        board: &[Card],
        workers: usize,
        memory_mib: usize,
        prices: bool,
    ) -> Result<QueryCost, String> {
        let game = &self.game;
        let blocks = &game.map.blocks;
        let b = blocks.get(node).ok_or("unknown betting node")?;
        let seat = b.actor.ok_or("choose an upcoming decision")?;
        let cards = game.cards();
        if cards.lookup(board).is_none() || b.len != board.len() + 1 {
            return Err("choose a decision one street after this board".into());
        }
        let n = cards.hands().iter().map(Vec::len).sum::<usize>();
        let fixed = game.profile_bytes()
            + size_of::<StreetReport>()
            + size_of::<Population>()
            + 2 * n * size_of::<f64>()
            + size_of::<[bool; chop_solver::equity::COMBOS]>()
            + 52 * size_of::<Sample>()
            + (52 - board.len()) * size_of::<StreetCard>()
            + (53 - board.len()) * b.width * size_of::<f64>();
        let by_hand = game.table.work(game.stats()).by_hand;
        let mut worker = size_of::<Support>()
            + cards.hands()[seat].len() * (size_of::<bool>() + size_of::<f64>())
            + usize::from(by_hand) * (size_of::<Pool>() + 3 * Pool::MATRIX_BYTES);
        if blocks[b.parent].len == b.len {
            worker += size_of::<[Vec<f64>; 3]>() + n * size_of::<f64>();
        }
        let mut units = if by_hand { n } else { cards.triples() };
        if prices {
            worker += self.evaluation_bytes() - game.profile_bytes();
            // A deeper subtree may include many later chance copies.
            units = units.max(b.span);
        }
        QueryCost::cards(
            fixed,
            worker,
            units * (52 - board.len()),
            workers,
            memory_mib,
            "street report",
        )
    }

    /// Show how the next card changes one decision on the following street.
    /// When earlier actions on that street are part of the line, each card
    /// is weighted by its chance of reaching the selected decision.
    pub fn next_actions(
        &self,
        node: usize,
        board: &[Card],
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<StreetReport, String> {
        self.filtered_actions(node, board, None, workers, memory_mib, cancel)
    }

    /// Observe a subset of one seat's original holdings, including a
    /// folded seat. Restrict the population without changing anyone's
    /// strategy. The filter must fit the board before the upcoming card.
    pub fn filtered_actions(
        &self,
        node: usize,
        board: &[Card],
        filter: Option<HandFilter<'_>>,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<StreetReport, String> {
        check(cancel)?;
        let cost = self.street_cost(node, board, workers, memory_mib)?;
        self.collect_actions(node, board, filter, cost, false, cancel)
    }
    /// As [Self::filtered_actions], also pricing the remaining strategy
    /// after each card. The original policies apply to every future action.
    pub fn priced_actions(
        &self,
        node: usize,
        board: &[Card],
        filter: Option<HandFilter<'_>>,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<StreetReport, String> {
        check(cancel)?;
        let cost = self.priced_street_cost(node, board, workers, memory_mib)?;
        self.collect_actions(node, board, filter, cost, true, cancel)
    }
    fn collect_actions(
        &self,
        node: usize,
        board: &[Card],
        filter: Option<HandFilter<'_>>,
        cost: QueryCost,
        prices: bool,
        cancel: &AtomicBool,
    ) -> Result<StreetReport, String> {
        let game = &self.game;
        let visible = game.cards().lookup(board).unwrap();
        let b = game.map.blocks[node];
        let seat = b.actor.unwrap();
        // Only strategy factors on this next street depend on the new
        // card. The prefix can be computed once for every possible deal.
        let mut first = node;
        while game.map.blocks[game.map.blocks[first].parent].len == b.len {
            first = game.map.blocks[first].parent;
        }
        let Population { reach, initial } = self.observed(first, board, filter)?;
        let mut samples = vec![Sample::default(); 52];
        let sweep = Sweep::new(game, cancel);
        cost.fill_with(
            &mut samples,
            || {
                (
                    prices.then(|| sweep.workspace()),
                    (first != node).then(|| reach.clone()),
                )
            },
            |(work, local), (i, out)| {
                check(cancel)?;
                if board.contains(&(i as Card)) {
                    return Ok(());
                }
                let mut cards = [0; 5];
                cards[..board.len()].copy_from_slice(board);
                cards[board.len()] = i as Card;
                let next = &cards[..b.len];
                let cols = game.columns(node, next).unwrap();
                let reach = if let Some(next_reach) = local {
                    for (to, from) in next_reach.iter_mut().zip(&reach) {
                        to.copy_from_slice(from);
                    }
                    self.actions_since(first, node, next, next_reach);
                    &*next_reach
                } else {
                    &reach
                };
                let support = game
                    .table
                    .support(seat, next, reach, initial.as_ref(), cancel)?;
                out.prior = support.board_mass;
                for (h, (&other, &own)) in support.opposing.iter().zip(&reach[seat]).enumerate() {
                    let w = other * own;
                    if w == 0. {
                        continue;
                    }
                    out.mass += w;
                    for a in 0..b.width {
                        out.actions[a] += w * self.probability(cols, h, a);
                    }
                }
                if out.mass > 0.
                    && let Some(work) = work
                {
                    let public = game.cards().lookup(next).unwrap();
                    let rows = &self.policy[cols.start..cols.start + b.span];
                    out.net = sweep.on_board(node, public, reach, rows, work)?;
                }
                Ok(())
            },
        )?;
        let mut total = Sample::default();
        // Each private deal permits exactly 52 - visible - 6 cards.
        // Thus summing unnormalized masses gives a common denominator.
        for s in &samples {
            total.prior += s.prior;
            total.mass += s.mass;
            for (v, w) in total.net.iter_mut().zip(s.net) {
                *v += w;
            }
            for i in 0..b.width {
                total.actions[i] += s.actions[i];
            }
        }
        let net = |s: &Sample| (prices && s.mass > 0.).then(|| s.net.map(|v| v / s.mass));
        let mut rows = Vec::with_capacity(52 - board.len());
        for (i, s) in samples.into_iter().enumerate() {
            if s.prior > 0. {
                rows.push(StreetCard {
                    card: i as Card,
                    prior_probability: s.prior / total.prior,
                    reach: (s.mass / s.prior).min(1.),
                    net: net(&s),
                    probability: (total.mass > 0.).then(|| s.mass / total.mass),
                    rates: rates(&s.actions[..b.width], s.mass),
                });
            }
        }
        check(cancel)?;
        Ok(StreetReport {
            visible,
            net: net(&total),
            cost,
            seat,
            reach: (total.prior > 0.).then(|| (total.mass / total.prior).min(1.)),
            rates: rates(&total.actions[..b.width], total.mass),
            rows,
        })
    }
}
