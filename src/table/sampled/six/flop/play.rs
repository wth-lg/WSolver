//! One practice hand. Choices depend on the actor's cards and the public
//! line. The simulation keeps the private draw until a contested showdown.
mod through;
use super::{Action, Deal, SEATS, Study, combo_cards};
use crate::{play::Random, table::streets::Node};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone)]
pub struct Practice {
    hero: usize,
    entered_after: usize,
    through: bool,
    previous: Vec<through::Round>,
    study: Arc<Study>,
    deal: Deal,
    index: usize,
    history: Vec<(usize, Action)>,
    moves: Random,
    fallback: bool,
}

impl Study {
    /// Pin the first player to a physical pair, or draw from the distribution
    /// conditional on the earlier line and board. Reusing a round repeats the
    /// deal. Reserve 4096 proposals per round after the built-in checks.
    pub fn practice(
        self: &Arc<Self>,
        round: u32,
        hand: Option<u16>,
        cancel: &AtomicBool,
    ) -> Result<Option<Practice>, String> {
        self.deal(None, round, hand, cancel)
    }

    /// Start in the acting seat after these public moves on this street.
    /// Each round has its own block of 4096 attempts away from ordinary
    /// practice. The same round and inputs repeat the deal.
    pub fn practice_at(
        self: &Arc<Self>,
        line: &[(usize, Action)],
        round: u32,
        hand: Option<u16>,
        cancel: &AtomicBool,
    ) -> Result<Option<Practice>, String> {
        self.deal(Some(line), round, hand, cancel)
    }

    fn deal(
        self: &Arc<Self>,
        line: Option<&[(usize, Action)]>,
        round: u32,
        hand: Option<u16>,
        cancel: &AtomicBool,
    ) -> Result<Option<Practice>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let o = self.options();
        let end = o.start + u64::from(o.batches) * o.batch_size as u64;
        const ATTEMPTS: u64 = 4096;
        let here = self.plan().tree().replay(line.unwrap_or_default())?;
        let hero = here
            .actor()
            .ok_or("Choose a decision before the betting round ends.")?;
        // Each region spans 2^44 proposals across all u32 round numbers.
        let region = if line.is_some() { 1 << 45 } else { 1 << 27 };
        let start = end + region + u64::from(round) * ATTEMPTS;
        self.plan().fresh(o.seed, start, ATTEMPTS)?;
        let f = self.plan().start();
        let mut chance = if line.is_some() {
            f.given_line(
                o.seed,
                start,
                hand.map(|id| (hero, id)),
                &self.path(here.index()),
            )?
        } else {
            f.for_play(o.seed, start, hand)?
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .map_err(|e| e.to_string())?;
        let salt = if line.is_some() {
            0x20d0_6c15_e932_a945
        } else {
            0
        };
        let stream = o.seed ^ salt ^ u64::from(round).wrapping_mul(0xa076_1d64_78bd_642f);
        let mut accept = Random(stream ^ 0x91e1_0da5_c79e_7b1d);
        while chance.position() < start + ATTEMPTS {
            let Some(deals) = chance.next_batch(32, &pool, cancel)? else {
                return Ok(None);
            };
            for &deal in deals {
                if accept.pick([deal.weight, 1. - deal.weight].into_iter())? == 0 {
                    return Ok(Some(Practice {
                        hero,
                        entered_after: line.unwrap_or_default().len(),
                        through: false,
                        previous: Vec::new(),
                        study: Arc::clone(self),
                        deal,
                        index: here.index(),
                        history: line.unwrap_or_default().to_vec(),
                        moves: Random(stream ^ 0x7ac3_4499_b235_eb23),
                        fallback: deal.fallback != 0,
                    }));
                }
            }
        }
        Err("No matching deal in this round. Try another hand or a different line.".into())
    }
}

impl Practice {
    pub fn hero(&self) -> usize {
        self.hero
    }

    /// Number of actions on the initial street that preceded this drill.
    pub fn entered_after(&self) -> usize {
        self.entered_after
    }

    pub fn node(&self) -> Node<'_> {
        self.study.plan().tree().node(self.index).unwrap()
    }

    pub fn history(&self) -> &[(usize, Action)] {
        &self.history
    }

    fn showdown(&self) -> bool {
        let n = self.node();
        n.actor().is_none() && !self.waiting() && n.live_mask().count_ones() > 1
    }

    /// Only show an opponent's hand if they reached a showdown.
    pub fn cards(&self, seat: usize) -> Option<[u8; 2]> {
        let &id = self.deal.hands.get(seat)?;
        (seat == self.hero() || self.showdown() && self.node().live_mask() & (1 << seat) != 0)
            .then(|| combo_cards(id as usize))
    }

    pub fn board(&self) -> &[u8] {
        &self.deal.board[..if self.showdown() {
            5
        } else {
            self.study.plan().start().community().len()
        }]
    }

    /// Did a sampled prior action or automated reply need the uniform
    /// fallback? Withhold this signal too until all betting is over.
    pub fn fallback(&self) -> Option<bool> {
        (self.node().actor().is_none() && !self.waiting()).then_some(self.fallback)
    }

    /// A learner may play any legal action even if its trained frequency is zero.
    pub fn choose(&mut self, action: Action) -> Result<(), &'static str> {
        self.advance(self.hero(), action)
    }

    fn advance(&mut self, actor: usize, action: Action) -> Result<(), &'static str> {
        self.index = self.node().play(actor, action)?.index();
        self.history.push((actor, action));
        Ok(())
    }

    /// Play a single move from the opponent's own learned distribution.
    pub fn reply(&mut self) -> Result<Action, &'static str> {
        let actor = self.node().actor().ok_or("This hand is over.")?;
        if actor == self.hero() {
            return Err("Choose your own action.");
        }
        let hand = self
            .study
            .hand(self.index, self.deal.hands[actor])
            .ok_or("Missing an opponent's strategy.")?;
        let which = self.moves.pick(hand.strategy().iter().copied())?;
        let action = self.study.decision(self.index).unwrap().actions[which];
        self.fallback |= hand.coverage.counterfactual == 0;
        self.advance(actor, action)?;
        Ok(action)
    }

    /// Actual net ticks for the entire hand. Grade choices separately
    /// using [Study::price_twice] on the public nodes before those actions.
    pub fn payments(&self) -> Option<[i64; SEATS]> {
        if self.waiting() {
            return None;
        }
        self.study.plan().showdown(self.deal.ranks).net(self.index)
    }
}
