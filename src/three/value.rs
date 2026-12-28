//! Exact deal enumeration for a single fixed policy. All nets start on the turn.
use super::*;
use inspect::{probability, product};

mod parallel;
mod train;
use parallel::Workers;
use train::Update;
pub use train::{TrainQuote, Trained};

/// One seat's turn-start net chips against two fixed opponents.
#[derive(Clone, Copy, Debug, Default)]
pub struct Values {
    pub policy: f64,
    /// May change every decision for this seat, based on its own cards
    /// and public history alone.
    pub best_response: f64,
}

impl Values {
    /// Unilateral gain, including any floating-point roundoff.
    pub fn gain(&self) -> f64 {
        self.best_response - self.policy
    }
}

#[derive(Debug)]
pub struct Price {
    pub action: Action,
    pub probability: f64,
    /// Conditional net chips after choosing this move and then following
    /// the fixed strategy, including all earlier payments since turn start.
    pub net: f64,
}

#[derive(Debug)]
pub struct Prices {
    /// In the same order as the public menu, even for unused moves.
    pub actions: Vec<Price>,
    pub policy: f64,
    /// Highest immediate action value with fixed continuation.
    pub best: f64,
}

/// Additional work and storage for one value query. Rank preparation also
/// evaluates at most 46 rivers per turn combo, or one for a selected river.
#[derive(Debug, Clone, Copy)]
pub struct ValueQuote {
    /// Candidate deal scans for formation, normalization, filtering each
    /// public edge and settling leaves, before card removal and pruning.
    pub deal_visits: usize,
    /// Extra vector payloads, including ranks, path weights and the result.
    /// Includes requested worker stacks. Excludes allocator and pool
    /// overhead, evaluator temporaries and caller frames.
    pub workspace_bytes: usize,
}

#[derive(Clone, Copy, Default)]
struct Deal {
    // Each range has at most 128 entries.
    hand: [u8; 3],
    weight: f64,
}

type Ranks = [Vec<[u32; 52]>; 3];

impl Branch {
    // Count a filter per public edge, a payment per leaf and the longest
    // path. Per lane, one path's worth of reach buffers is live at a time.
    fn shape(&self) -> (usize, usize) {
        match self {
            Self::End { .. } => (1, 1),
            Self::River(next) => {
                let (nodes, depth) = next.shape();
                (48 * (1 + nodes), 1 + depth)
            }
            Self::Decision(d) => d.children.iter().fold((0, 1), |(nodes, depth), child| {
                let (n, h) = child.shape();
                (nodes + 1 + n, depth.max(h + 1))
            }),
        }
    }
}

struct Plan {
    quote: ValueQuote,
    slots: usize,
    workers: usize,
}

impl Game {
    fn plan(&self, node: &Branch, actor: Option<usize>, workers: usize) -> Result<Plan, String> {
        let q = self.quote;
        let (workers, extra) = Workers::budget(workers, *q.combos.iter().max().unwrap())?;
        let (visits, depth) = node.shape();
        // Seats run sequentially. Reserve the largest simultaneous set
        // of opponent pairs, even when the shortest range has fewer lanes.
        let (deals, pairs) = if let Some(seat) = actor {
            let pairs = q.candidates / q.combos[seat];
            (pairs, pairs)
        } else {
            let max_pairs = q
                .combos
                .into_iter()
                .map(|n| (q.candidates / n) * workers.min(n))
                .max()
                .unwrap();
            (3 * q.candidates, max_pairs)
        };
        // Include deal formation and both normalization passes. The public
        // tree has one river boundary and at most five moves per street.
        let deal_visits = deals.checked_mul(visits + 3).ok_or("value work overflow")?;
        const LIMIT: usize = 64_000_000;
        if deal_visits > LIMIT {
            return Err(format!("up to {deal_visits} deal visits, limit {LIMIT}"));
        }
        let slots = depth
            .checked_mul(pairs)
            .ok_or("three-seat scratch overflow")?;
        let workspace_bytes = slots * size_of::<Deal>()
            + extra
            + q.combos.iter().sum::<usize>() * (size_of::<[u32; 52]>() + size_of::<f64>())
            + 4 * size_of::<Price>();
        let bytes = q.game_bytes + q.policy_bytes + workspace_bytes;
        if bytes > self.cap {
            return Err(format!(
                "profile and value query need {bytes} bytes, limit {}",
                self.cap
            ));
        }
        Ok(Plan {
            slots,
            workers,
            quote: ValueQuote {
                deal_visits,
                workspace_bytes,
            },
        })
    }

    fn ranks(&self, river: Option<Card>, cancel: &AtomicBool) -> Result<Ranks, String> {
        let mut ranks = [Vec::new(), Vec::new(), Vec::new()];
        let [a, b, c, d] = self.board;
        for (out, range) in ranks.iter_mut().zip(&self.hands) {
            out.try_reserve_exact(range.len())
                .map_err(|_| "cannot allocate three-seat ranks")?;
            for hand in range {
                check(cancel)?;
                let [x, y] = hand.cards;
                let mut row = [0; 52];
                for r in 0..52 {
                    if river.is_none_or(|card| card == r)
                        && !self.board.contains(&r)
                        && !hand.holds(r)
                    {
                        row[r as usize] = chop_solver::eval::evaluate(&[a, b, c, d, r, x, y]);
                    }
                }
                out.push(row);
            }
        }
        Ok(ranks)
    }
}

impl Plan {
    fn scratch(&self) -> Result<Vec<Deal>, String> {
        let mut deals = Vec::new();
        deals
            .try_reserve_exact(self.slots)
            .map_err(|_| "cannot allocate three-seat value workspace")?;
        deals.resize(self.slots, Deal::default());
        Ok(deals)
    }
}

struct Pass<'a, 'u> {
    profile: &'a Profile,
    ranks: &'a Ranks,
    cancel: &'a AtomicBool,
    seat: usize,
    hand: usize,
    own: f64,
    update: Option<&'a mut Update<'u>>,
}

impl Pass<'_, '_> {
    // Fix only the responder's hand. The other two seats retain joint
    // disjoint support, including the cards of a folded or all-in player.
    fn deals(&self, reach: &[Vec<f64>; 3], out: &mut [Deal]) -> Result<usize, String> {
        let hands = &self.profile.game.hands;
        let s = self.seat;
        let own = &hands[s][self.hand];
        let (a, b) = ((s + 1) % 3, (s + 2) % 3);
        let mut n = 0;
        for (i, x) in hands[a].iter().enumerate() {
            check(self.cancel)?;
            if own.overlaps(x) || reach[a][i] == 0. {
                continue;
            }
            for (j, y) in hands[b].iter().enumerate() {
                if own.overlaps(y) || x.overlaps(y) || reach[b][j] == 0. {
                    continue;
                }
                let mut hand = [0; 3];
                hand[s] = self.hand as u8;
                hand[a] = i as u8;
                hand[b] = j as u8;
                // Own reach cancels in a price and is applied once at the root.
                let weight = product(reach[a][i], reach[b][j])?;
                out[n] = Deal { hand, weight };
                n += 1;
            }
        }
        Ok(n)
    }

    fn net(&self, deal: Deal, river: Option<Card>, pots: &[Layer], paid: f32) -> f64 {
        // Before the river every terminal has a sole survivor. Single-seat
        // layers already include uncalled chips, so award them just once.
        let rank = [0, 1, 2]
            .map(|i| river.map_or(0, |r| self.ranks[i][deal.hand[i] as usize][r as usize]));
        let mut net = -f64::from(paid);
        'layer: for pot in pots {
            if !pot.eligible[self.seat] {
                continue;
            }
            let mut ties = 0;
            for (i, &value) in rank.iter().enumerate() {
                if pot.eligible[i] {
                    if value > rank[self.seat] {
                        continue 'layer;
                    }
                    if value == rank[self.seat] {
                        ties += 1;
                    }
                }
            }
            net += f64::from(pot.amount) / f64::from(ties);
        }
        net
    }

    fn walk(
        &mut self,
        node: &Branch,
        river: Option<Card>,
        deals: &[Deal],
        scratch: &mut [Deal],
    ) -> Result<Values, String> {
        check(self.cancel)?;
        let mut value = Values::default();
        match node {
            Branch::End { pots, put } => {
                for &deal in deals {
                    value.policy +=
                        product(deal.weight, self.net(deal, river, pots, put[self.seat]))?;
                }
                value.best_response = value.policy;
            }
            Branch::Decision(d) if d.seat == self.seat => {
                // One move for this entire information set. Keep even a
                // zero-policy child available to the responder.
                let row = self.profile.rows(d, river).nth(self.hand).unwrap();
                value.best_response = f64::NEG_INFINITY;
                let own = self.own;
                // Check, up to two opening sizes and all-in. Facing a bet
                // there is only fold or call in this no-raise game.
                let mut actions = [0.; 4];
                for (i, (&prob, child)) in row.iter().zip(&d.children).enumerate() {
                    if self.update.is_some() {
                        self.own = product(own, prob)?;
                    }
                    let v = self.walk(child, river, deals, scratch)?;
                    actions[i] = v.policy;
                    value.policy += product(prob, v.policy)?;
                    value.best_response = value.best_response.max(v.best_response);
                }
                self.own = own;
                if let Some(update) = &mut self.update {
                    let start = d.column as usize + d.board_column(&self.profile.game, river);
                    update.record(start, own, row, &actions[..row.len()], value.policy)?;
                }
            }
            Branch::Decision(d) => {
                let rows = &self.profile.policy[d.rows(&self.profile.game, river)];
                for (col, child) in d.children.iter().enumerate() {
                    self.branch(&mut value, child, river, deals, scratch, |deal| {
                        rows[deal.hand[d.seat] as usize * d.actions.len() + col]
                    })?;
                }
            }
            Branch::River(child) => {
                let game = &self.profile.game;
                for card in 0..52 {
                    if game.board.contains(&card) || game.hands[self.seat][self.hand].holds(card) {
                        continue;
                    }
                    self.branch(&mut value, child, Some(card), deals, scratch, |deal| {
                        if (0..3).any(|i| game.hands[i][deal.hand[i] as usize].holds(card)) {
                            0.
                        } else {
                            1. / 42.
                        }
                    })?;
                }
            }
        }
        Ok(value)
    }

    fn branch(
        &mut self,
        sum: &mut Values,
        child: &Branch,
        river: Option<Card>,
        deals: &[Deal],
        scratch: &mut [Deal],
        probability: impl Fn(&Deal) -> f64,
    ) -> Result<(), String> {
        check(self.cancel)?;
        let (next, rest) = scratch.split_at_mut(deals.len());
        let mut n = 0;
        for deal in deals {
            let weight = product(deal.weight, probability(deal))?;
            if weight > 0. {
                next[n] = Deal { weight, ..*deal };
                n += 1;
            }
        }
        // With no opponent reach the regret increment is zero. Training
        // still discounts prior regrets and records the player's own mix.
        if n > 0 || self.update.is_some() {
            let v = self.walk(child, river, &next[..n], rest)?;
            sum.policy += v.policy;
            sum.best_response += v.best_response;
        }
        Ok(())
    }
}

struct Workspace {
    ranks: Ranks,
    reach: [Vec<f64>; 3],
    scratch: Vec<Deal>,
    workers: Workers,
}

impl Workspace {
    fn new(game: &Game, workers: usize, cancel: &AtomicBool) -> Result<Self, String> {
        check(cancel)?;
        let plan = game.plan(&game.tree, None, workers)?;
        Ok(Self {
            scratch: plan.scratch()?,
            ranks: game.ranks(None, cancel)?,
            reach: game.weights(),
            workers: Workers::new(plan.workers, *game.quote.combos.iter().max().unwrap())?,
        })
    }

    fn seat(
        &mut self,
        profile: &Profile,
        seat: usize,
        cancel: &AtomicBool,
        update: Option<Update<'_>>,
    ) -> Result<Values, String> {
        let g = &profile.game;
        let mut value = self.workers.run(
            g.hands[seat].len(),
            &mut self.scratch,
            update,
            |hand, scratch, mut part| {
                let mut pass = Pass {
                    profile,
                    ranks: &self.ranks,
                    cancel,
                    seat,
                    hand,
                    own: 1.,
                    update: part.as_mut(),
                };
                let n = pass.deals(&self.reach, scratch)?;
                if n == 0 && pass.update.is_none() {
                    return Ok(Values::default());
                }
                let (deals, rest) = scratch.split_at_mut(n);
                let v = pass.walk(&g.tree, None, deals, rest)?;
                Ok(Values {
                    policy: product(self.reach[seat][hand], v.policy)?,
                    best_response: product(self.reach[seat][hand], v.best_response)?,
                })
            },
        )?;
        value.policy /= g.prior;
        value.best_response /= g.prior;
        Ok(value)
    }

    fn measure(&mut self, profile: &Profile, cancel: &AtomicBool) -> Result<[Values; 3], String> {
        let mut values = [Values::default(); 3];
        for (seat, value) in values.iter_mut().enumerate() {
            *value = self.seat(profile, seat, cancel, None)?;
        }
        check(cancel)?;
        Ok(values)
    }
}

impl Profile {
    /// Estimate one root measurement, including all three responses.
    /// Value queries allow at most 64 million candidate deal visits and
    /// must fit the game's original memory limit alongside its policy.
    pub fn evaluation_quote(&self) -> Result<ValueQuote, String> {
        self.evaluation_quote_with_workers(1)
    }

    /// Quote a root measurement with one to four private-hand workers.
    pub fn evaluation_quote_with_workers(&self, workers: usize) -> Result<ValueQuote, String> {
        Ok(self.game.plan(&self.game.tree, None, workers)?.quote)
    }

    /// Evaluate each seat in input order. Each response fixes both other
    /// strategies. These gains measure deviations, without a convergence claim.
    pub fn evaluate(&self, cancel: &AtomicBool) -> Result<[Values; 3], String> {
        self.evaluate_with_workers(1, cancel)
    }

    /// Measure with one to four workers, reducing hands in input order.
    pub fn evaluate_with_workers(
        &self,
        workers: usize,
        cancel: &AtomicBool,
    ) -> Result<[Values; 3], String> {
        Workspace::new(&self.game, workers, cancel)?.measure(self, cancel)
    }

    /// Estimate one acting hand's prices at this decision. This can fit
    /// even when measuring all three root responses would exceed the cap.
    pub fn price_quote(&self, line: &[Step], cancel: &AtomicBool) -> Result<ValueQuote, String> {
        let cursor = self.follow(line, cancel)?;
        let Branch::Decision(d) = cursor.node else {
            return Err("expected a decision".into());
        };
        Ok(self.game.plan(cursor.node, Some(d.seat), 1)?.quote)
    }

    /// Price each move conditional on this public decision and the acting
    /// hand (either order). None means the line or hand has zero joint mass.
    /// Invalid paths and hands outside the actor's live range are errors.
    pub fn price(
        &self,
        line: &[Step],
        cards: [Card; 2],
        cancel: &AtomicBool,
    ) -> Result<Option<Prices>, String> {
        let cursor = self.follow(line, cancel)?;
        let Branch::Decision(d) = cursor.node else {
            return Err("expected a decision".into());
        };
        let seat = d.seat;
        let g = &self.game;
        let hand = g.hands[seat]
            .iter()
            .position(|h| h.cards == cards || h.cards == [cards[1], cards[0]])
            .ok_or("hand outside the acting range")?;
        if cursor.river.is_some_and(|r| cards.contains(&r)) {
            return Err("hand blocked by the river".into());
        }
        if cursor.reach[seat][hand] == 0. {
            return Ok(None);
        }
        let mut scratch = g.plan(cursor.node, Some(seat), 1)?.scratch()?;
        let ranks = g.ranks(cursor.river, cancel)?;
        let mut pass = Pass {
            profile: self,
            ranks: &ranks,
            cancel,
            seat,
            hand,
            own: 1.,
            update: None,
        };
        let n = pass.deals(&cursor.reach, &mut scratch)?;
        if n == 0 {
            return Ok(None);
        }
        let (deals, rest) = scratch.split_at_mut(n);
        let mass = deals.iter().map(|deal| deal.weight).sum();
        for deal in &mut *deals {
            deal.weight = probability(deal.weight, mass)?;
        }
        let row = self.rows(d, cursor.river).nth(hand).unwrap();
        let mut actions = Vec::with_capacity(row.len());
        let mut policy = 0.;
        let mut best = f64::NEG_INFINITY;
        for ((&action, child), &probability) in d.actions.iter().zip(&d.children).zip(row) {
            let net = pass.walk(child, cursor.river, deals, rest)?.policy;
            policy += product(probability, net)?;
            best = best.max(net);
            actions.push(Price {
                action,
                probability,
                net,
            });
        }
        check(cancel)?;
        Ok(Some(Prices {
            actions,
            policy,
            best,
        }))
    }
}
