use super::{Action, Entry, Game, MAX_RAISES, Menu, Position, Postflop, Start, Street, Tree};
use crate::table::{MAX_SEATS, MAX_SIZES};

/// Each size resolves to a street total in ticks. Pot and multiple sizes
/// round to the nearest tick (halves up) and cap at the actor's full stack.
/// The usual minimum bet, raise and reopening rules still apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Size {
    /// A literal street total. Ignored when larger than the stack.
    To(u32),
    /// Hundredths of a percent. 5000 means half of the pot after calling,
    /// added to the current price. Also works as an opening bet.
    Pot(u16),
    /// Hundredths of the current price. 250 means raise to 2.5 times it.
    Times(u16),
    AllIn,
}

/// A betting level, starting with the opening bet. Up to four explicit
/// sizes plus all-in per list. Each seat override replaces the whole list.
/// An empty list offers only passive choices.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub common: Vec<Size>,
    pub overrides: Vec<(usize, Vec<Size>)>,
}

/// Up to eight betting levels on each street. Short all-ins consume a level.
/// An empty street checks through without adding decisions.
#[derive(Clone, Debug, Default)]
pub struct Sizes {
    pub flop: Vec<Level>,
    pub turn: Vec<Level>,
    pub river: Vec<Level>,
}

impl Tree {
    /// Build the same public game as [Tree::from_board], sizing each bet at
    /// the decision where it is offered. Duplicate actions merge after rounding.
    ///
    /// ```
    /// use wsolver::table::{Action::*, streets::{Start, Street, Level, Sizes, Size::*, Tree}};
    /// let start = Start {
    ///     street: Street::River, button: 2, stacks: vec![100; 3],
    ///     pot: 12, min_bet: 1,
    /// };
    /// let half = Level { common: vec![Pot(5000)], ..Default::default() };
    /// let sizes = Sizes { river: vec![half.clone(), half], ..Default::default() };
    /// let tree = Tree::with_sizes(start, &sizes, 1000)?;
    /// // Bet 6, call 6. Calling would make 30, so a half-pot raise is to 21.
    /// tree.replay(&[(0, RaiseTo(6)), (1, Call), (2, RaiseTo(21))])?;
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn with_sizes(start: Start, sizes: &Sizes, max_nodes: usize) -> Result<Self, &'static str> {
        let post = sizes.template(start.stacks.len())?;
        Self::board(start, &post, Some(sizes), max_nodes)
    }

    /// Replay from the blinds to the first decision of a board street.
    /// As in [Tree::at_street], all active streets before the target
    /// must be complete. Resolve each size at the actual decision,
    /// including any earlier raises. The node budget excludes the prefix.
    /// This builds a public tree only. Condition the card distribution
    /// on this history separately.
    pub fn at_street_with_sizes(
        game: &Game,
        sizes: &Sizes,
        line: &[(usize, Action)],
        target: Street,
        max_nodes: usize,
    ) -> Result<Self, &'static str> {
        let post = sizes.template(game.stacks.len())?;
        if !post
            .rounds()
            .iter()
            .any(|(s, m)| *s == target && !m.is_empty())
        {
            return Err("choose a configured postflop street");
        }
        Self::build(
            game,
            &post,
            Entry::StreetStart(target, line, Some(sizes)),
            max_nodes,
        )
    }
}

impl Sizes {
    /// Translate the remaining streets into betting order without
    /// mistaking a folded seat's menu for a surviving player's menu.
    pub(crate) fn last_two(mut self, count: usize, live: [usize; 2]) -> Result<Self, &'static str> {
        self = self.for_pair(count, live)?;
        self.flop.clear();
        Ok(self)
    }

    pub(crate) fn for_pair(mut self, count: usize, live: [usize; 2]) -> Result<Self, &'static str> {
        self.template(count)?;
        for level in self
            .flop
            .iter_mut()
            .chain(&mut self.turn)
            .chain(&mut self.river)
        {
            level.overrides.retain_mut(|(seat, _)| {
                if let Some(i) = live.iter().position(|v| v == seat) {
                    *seat = i;
                    true
                } else {
                    false
                }
            });
        }
        Ok(self)
    }

    fn template(&self, seats: usize) -> Result<Postflop, &'static str> {
        if !(2..=MAX_SEATS).contains(&seats) {
            return Err("expected 2–9 seats at the table");
        }
        let template = |levels: &[Level]| {
            if levels.len() > MAX_RAISES {
                return Err("at most eight betting levels per postflop street");
            }
            for (depth, level) in levels.iter().enumerate() {
                validate(&level.common, depth)?;
                let mut seen = 0u16;
                for (seat, sizes) in &level.overrides {
                    if *seat >= seats || seen & (1 << seat) != 0 {
                        return Err("supply at most one override per seat at the table");
                    }
                    seen |= 1 << seat;
                    validate(sizes, depth)?;
                }
            }
            Ok(vec![Menu::default(); levels.len()])
        };
        Ok(Postflop {
            flop: template(&self.flop)?,
            turn: template(&self.turn)?,
            river: template(&self.river)?,
        })
    }
}

fn validate(list: &[Size], depth: usize) -> Result<(), &'static str> {
    if list.len() > MAX_SIZES + 1
        || list.iter().filter(|&&s| s != Size::AllIn).count() > MAX_SIZES
        || list.iter().filter(|&&s| s == Size::AllIn).count() > 1
    {
        return Err("use at most four sizes and one all-in per menu");
    }
    for &size in list {
        match size {
            Size::To(0) | Size::Pot(0) => return Err("use positive chip and pot sizes"),
            Size::Times(x) if depth == 0 || x <= 100 => {
                return Err("multiples above 1x apply only to raises");
            }
            _ => {}
        }
    }
    Ok(())
}

impl Sizes {
    pub(super) fn resolve(
        &self,
        post: &mut Postflop,
        node: Position,
        seat: usize,
        pot: u32,
        stack: u32,
    ) {
        let (levels, menus) = match node.street {
            Street::Flop => (&self.flop, &mut post.flop),
            Street::Turn => (&self.turn, &mut post.turn),
            Street::River => (&self.river, &mut post.river),
            Street::Preflop => unreachable!(),
        };
        let depth = node.round.depth as usize;
        let Some(level) = levels.get(depth) else {
            return;
        };
        let list = level
            .overrides
            .iter()
            .find(|(i, _)| *i == seat)
            .map_or(&level.common, |(_, l)| l);
        let menu = &mut menus[depth];
        menu.to.clear();
        menu.all_in = false;
        let paid = node.round.bets[seat];
        let cap = u64::from(stack - (node.committed[seat] - paid));
        let price = u64::from(node.round.price);
        // At most ten u32 amounts and the call, scaled by one u16.
        let after_call =
            u64::from(pot) + node.committed.iter().map(|&p| u64::from(p)).sum::<u64>() + price
                - u64::from(paid);
        for &size in list {
            let to = match size {
                Size::To(to) => to,
                Size::Pot(p) => {
                    (price + (after_call * u64::from(p) + 5000) / 10000).min(cap) as u32
                }
                Size::Times(x) => ((price * u64::from(x) + 50) / 100).min(cap) as u32,
                Size::AllIn => {
                    menu.all_in = true;
                    continue;
                }
            };
            menu.to.push(to);
        }
        menu.to.sort_unstable();
        menu.to.dedup();
    }
}
