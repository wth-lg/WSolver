use super::{AtomicBool, Card, Chance, Flop, Runouts, ThreadPool};
use crate::table::streets::{Sizes, Start, Street, Tree};
use std::{ops::Range, sync::Arc};

/// Amounts in table ticks. The two seats always appear in betting order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chips {
    pub pot: u32,
    pub left: [u32; 2],
    pub paid: [u32; 2],
    pub blind: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Choice {
    pub side: usize,
    pub street: Street,
    pub children: Range<usize>,
    pub cells: Range<usize>,
}

impl Choice {
    pub fn river(&self) -> bool {
        self.street == Street::River
    }
}

/// Numeric storage used by the joint trainer, in bytes. Excludes the
/// public tree, rank ordering, fold tables, allocator and thread overhead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub nodes: usize,
    pub hands: [usize; 2],
    pub cells: usize,
    pub matrices: usize,
    pub traversal: usize,
    pub strategies: usize,
    pub checkdown: usize,
}

impl Cost {
    pub fn bytes(self) -> usize {
        self.matrices + self.traversal + self.strategies + self.checkdown
    }

    fn count(tree: &Tree, chance: &Chance, cells: usize, cache: Option<usize>) -> Self {
        let hands = chance.hands().map(<[_]>::len);
        Self {
            nodes: tree.node_count(),
            hands,
            cells,
            matrices: chance.matrix_bytes(),
            traversal: super::sweep::buffers(tree.node_count(), hands, cache.is_some()),
            strategies: 4 * cells * size_of::<f64>(),
            checkdown: cache.unwrap_or(0),
        }
    }
}

pub(super) struct Layout {
    tree: Tree,
    chips: Chips,
    rows: Vec<Option<Choice>>,
    turn: usize,
    river: usize,
}

impl Layout {
    pub(super) fn new(chance: &Chance, chips: Chips, sizes: &Sizes) -> Result<Self, &'static str> {
        Self::starting(chance, chips, sizes, Street::Turn)
    }

    pub(super) fn starting(
        chance: &Chance,
        chips: Chips,
        sizes: &Sizes,
        street: Street,
    ) -> Result<Self, &'static str> {
        if chips.paid.iter().map(|&x| u64::from(x)).sum::<u64>() > u64::from(chips.pot) {
            return Err("The pot must include both players' earlier payments.");
        }
        let start = Start {
            street,
            button: 1,
            pot: chips.pot,
            stacks: chips.left.to_vec(),
            min_bet: chips.blind,
        };
        let tree = Tree::with_sizes(start, sizes, 4096)?;
        let mut turn = 0usize;
        let mut river = 0usize;
        let hands = chance.hands();
        let rows = (0..tree.node_count())
            .map(|index| {
                let node = tree.node(index).unwrap();
                let side = node.actor()?;
                let mut actions = node.choices();
                let count = actions.len();
                let first = actions.next().unwrap().1.index();
                let later = node.street() == Street::River;
                let offset = if later { &mut river } else { &mut turn };
                let begin = *offset;
                *offset += count * hands[side].len();
                Some(Choice {
                    side,
                    street: node.street(),
                    children: first..first + count,
                    cells: begin..*offset,
                })
            })
            .collect();
        river
            .checked_mul(super::RIVERS)
            .and_then(|r| r.checked_add(turn))
            .ok_or("The turn and river layout is too large.")?;

        Ok(Self {
            tree,
            chips,
            rows,
            turn,
            river,
        })
    }

    pub(super) fn cost(&self, chance: &Chance) -> Cost {
        Cost::count(
            &self.tree,
            chance,
            self.turn + super::RIVERS * self.river,
            None,
        )
    }

    pub(super) fn cached_cost(&self, chance: &Chance) -> Result<Cost, &'static str> {
        if self.river != 0 {
            return Err("Only cache showdowns when no river betting is allowed.");
        }
        let cache = super::checkdown::cache_bytes(chance);
        Ok(Cost::count(&self.tree, chance, self.turn, Some(cache)))
    }

    pub(super) fn finish(self, cards: Arc<Runouts>) -> Result<Plan, &'static str> {
        let Self {
            tree,
            chips,
            rows,
            turn,
            river,
        } = self;
        let pay = super::prices::outcomes(&tree)?;
        let exits = rows
            .iter()
            .flatten()
            .filter(|r| !r.river())
            .flat_map(|r| r.children.clone())
            .filter(|&j| rows[j].as_ref().is_none_or(Choice::river))
            .collect();
        Ok(Plan {
            cards,
            chips,
            tree,
            turn,
            river,
            rows,
            pay,
            exits,
            cache: None,
        })
    }
}

impl Chance {
    /// Compute the proposed game's training budget before materializing
    /// any matrix. Seat numbers in the menus are in betting order.
    pub fn cost(&self, chips: Chips, sizes: &Sizes) -> Result<Cost, &'static str> {
        Ok(Layout::new(self, chips, sizes)?.cost(self))
    }
}

/// A public betting tree over a fixed joint distribution. Public decisions
/// on different river cards can share betting rules, never strategy cells.
pub struct Plan {
    pub(super) cards: Arc<Runouts>,
    pub(super) tree: Tree,
    pub(super) chips: Chips,
    pub(super) rows: Vec<Option<Choice>>,
    pub(super) exits: Vec<usize>,
    pub(super) cache: Option<super::checkdown::Cache>,
    pub(super) pay: [Vec<super::prices::Pay>; 2],
    pub(super) turn: usize,
    pub(super) river: usize,
}

impl Plan {
    /// Build from a single frozen public line to keep cards and chips together.
    /// `limit` is the river matrix budget in bytes.
    pub fn from_line(
        line: &Flop,
        sizes: &Sizes,
        limit: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Self>, &'static str> {
        let Some(q) = Chance::from_line(line, pool, stop)? else {
            return Ok(None);
        };
        let chips = Chips {
            pot: line
                .pot()
                .try_into()
                .map_err(|_| "Turn pot exceeds the supported chip count.")?,
            left: q.seats().map(|s| line.remaining()[s]),
            paid: q.seats().map(|s| line.committed()[s]),
            blind: line.game().big_blind,
        };
        let Some(cards) = q.runouts(limit, pool, stop)? else {
            return Ok(None);
        };
        Self::new(Arc::new(cards), chips, sizes).map(Some)
    }

    /// Reuse the same cards for multiple bet menus. The previous
    /// contributions are part of the common pot, never charged again.
    pub fn new(cards: Arc<Runouts>, chips: Chips, sizes: &Sizes) -> Result<Self, &'static str> {
        Layout::new(cards.chance(), chips, sizes)?.finish(cards)
    }

    pub fn cost(&self) -> Cost {
        Cost::count(
            &self.tree,
            self.cards.chance(),
            self.cells(),
            self.cache.as_ref().map(|v| v.bytes()),
        )
    }

    pub fn runouts(&self) -> &Arc<Runouts> {
        &self.cards
    }
    pub fn tree(&self) -> &Tree {
        &self.tree
    }
    pub fn chips(&self) -> Chips {
        self.chips
    }

    /// One shared turn block followed by a block per river in card order.
    /// Actions are contiguous columns of hands, in [Chance::hands] order.
    /// On a river, hands blocked by that card are unused padding.
    pub fn cells(&self) -> usize {
        self.turn + self.river * self.cards.cards().len()
    }

    pub fn actions(&self, node: usize, card: Option<Card>) -> Result<Range<usize>, &'static str> {
        let row = self
            .rows
            .get(node)
            .and_then(Option::as_ref)
            .ok_or("Choose a decision node.")?;
        let offset = match (row.river(), card) {
            (true, Some(c)) => {
                let r = self
                    .cards
                    .cards()
                    .position(|v| v == c)
                    .ok_or("Choose a river outside the turn board.")?;
                self.turn + r * self.river
            }
            (false, None) => 0,
            (true, None) => return Err("This decision needs a river card."),
            (false, Some(_)) => return Err("A turn strategy cannot see the river."),
        };
        Ok(offset + row.cells.start..offset + row.cells.end)
    }

    /// Locate an action frequency by tree action index and private pair.
    pub fn cell(
        &self,
        node: usize,
        card: Option<Card>,
        combo: u16,
        action: usize,
    ) -> Option<usize> {
        let row = self.rows.get(node)?.as_ref()?;
        let base = self.actions(node, card).ok()?.start;
        let hands = self.cards.chance().hands()[row.side];
        let i = hands.binary_search_by_key(&combo, |h| h.combo).ok()?;
        if action >= row.children.len() || card.is_some_and(|c| hands[i].cards.contains(&c)) {
            return None;
        }
        Some(base + action * hands.len() + i)
    }

    /// Return net ticks for both players from the start of this hand.
    /// For net ticks from the turn use [crate::table::streets::Node::settle].
    pub fn hand_net(&self, node: usize, strengths: [u32; 2]) -> Result<[i64; 2], &'static str> {
        let at = self.tree.node(node).ok_or("Unknown betting node.")?;
        let outcome = at.settle(&strengths)?;
        Ok(std::array::from_fn(|i| {
            outcome.net[i] - i64::from(self.chips.paid[i])
        }))
    }
}
