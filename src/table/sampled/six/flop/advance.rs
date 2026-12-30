//! Condition on a completed public betting round and one new board card.
//! Retain physical reach weights without keeping the previous solver alive.
use super::{
    super::{Options, Rule, Sampling},
    Action, Arc, COMBOS, Card, Flop, Prior, SEATS, Study, combo_cards,
};
use crate::table::streets::Postflop;

/// The actual fit for one round, including alternatives that no one took.
#[derive(Clone, Copy, Debug)]
pub struct StreetTraining {
    pub rule: Rule,
    pub sampling: Sampling,
    pub options: Options,
}

impl Study {
    fn current_training(&self) -> StreetTraining {
        StreetTraining {
            rule: self.rule(),
            sampling: self.sampling(),
            options: self.options(),
        }
    }

    /// Postflop fits in order, ending with the current study. The original
    /// size choices on each street are available from [super::Plan::menus].
    pub fn street_training(&self) -> impl DoubleEndedIterator<Item = StreetTraining> + '_ {
        self.plan()
            .start()
            .previous
            .iter()
            .flat_map(|h| h.training.iter().copied())
            .chain(std::iter::once(self.current_training()))
    }
}

pub(super) struct History {
    pub hands: Box<[[Prior; COMBOS]]>,
    pub menus: Postflop,
    pub training: Vec<StreetTraining>,
    pub starts: [usize; 2],
}

impl History {
    pub fn bytes(&self) -> usize {
        size_of::<Self>()
            + size_of_val(&*self.hands)
            + self.training.capacity() * size_of::<StreetTraining>()
            + [&self.menus.flop, &self.menus.turn, &self.menus.river]
                .into_iter()
                .map(|v| {
                    v.capacity() * size_of::<crate::table::Menu>()
                        + v.iter()
                            .map(|m| m.to.capacity() * size_of::<u32>())
                            .sum::<usize>()
                })
                .sum::<usize>()
    }
}

impl Study {
    /// Pass only actions taken on the current street, including all folds.
    /// This starts a separate study. Its prices assume a checkdown after
    /// this new round and cannot change the earlier strategy.
    pub fn advance(&self, line: &[(usize, Action)], card: Card) -> Result<Flop, &'static str> {
        let mut next = self.plan().start().clone();
        if next.board.len() == 5 {
            return Err("The river is the last card.");
        }
        if card >= 52 || next.board.contains(&card) {
            return Err("Choose an unused board card.");
        }
        let end = self.plan().tree().replay(line)?;
        if end.actor().is_some() {
            return Err("Finish betting before dealing another card.");
        }
        next.live = end.live_mask();
        if next.live.count_ones() < 2 {
            return Err("Only one player remains.");
        }
        next.committed.copy_from_slice(end.committed());
        let left = next.remaining();
        let stack = left[next.first()];
        if stack == 0
            || left
                .iter()
                .enumerate()
                .any(|(s, &x)| next.live & (1 << s) != 0 && x != stack)
        {
            return Err("Further betting needs equal live stacks with chips behind.");
        }

        // Conditioning on the public card removes its pairs from every
        // seat. The remaining board probability is constant for every
        // compatible tuple of six hands, including earlier folders.
        let mut hands = vec![
            [Prior {
                likelihood: 0.,
                fallback: false,
                observed: false
            }; COMBOS];
            SEATS
        ]
        .into_boxed_slice();
        for (seat, row) in hands.iter_mut().enumerate() {
            for (id, w) in row.iter_mut().enumerate() {
                if !combo_cards(id).contains(&card)
                    && let Some(p) = next.prior(seat, id as u16)
                {
                    *w = p;
                }
            }
        }
        let mut n = self.plan().tree().root();
        for &(seat, action) in line {
            let d = self
                .decision(n.index())
                .ok_or("No decision for this action.")?;
            let which = d
                .actions
                .iter()
                .position(|&a| a == action)
                .ok_or("Missing action in this strategy.")?;
            let row = &mut hands[seat];
            for (w, h) in row.iter_mut().zip(&d.hands) {
                w.likelihood *= h.strategy()[which];
                let missing = h.coverage.counterfactual == 0;
                w.fallback |= missing;
                w.observed &= !missing;
            }
            n = n.play(seat, action)?;
        }
        if hands
            .iter()
            .any(|row| row.iter().all(|w| w.likelihood == 0.))
        {
            return Err("A player cannot reach this board and line. Try another card or action.");
        }
        let mut training = next
            .previous
            .as_ref()
            .map(|h| h.training.clone())
            .unwrap_or_default();
        let mut starts = next.previous.as_ref().map_or([0; 2], |h| h.starts);
        starts[next.board.len() - 3] = next.line.len();
        training.push(self.current_training());
        next.previous = Some(Arc::new(History {
            hands,
            starts,
            training,
            menus: self.plan().menus.clone(),
        }));
        next.line.extend_from_slice(line);
        next.board.push(card);
        Ok(next)
    }
}
