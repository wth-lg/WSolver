//! Restricted no-limit betting. Seats run clockwise from zero. All amounts
//! use the same integer tick. [Tree] ends betting preflop. Use [streets::Tree]
//! for later betting rounds. Supply ranks from a runout to settle without rake.

pub mod cash;
pub mod deals;
pub mod external;
pub mod heads_up;
pub mod late;
pub mod sampled;
mod settlement;
pub mod streets;
pub mod train;
pub mod turn;
pub use settlement::{Pot, Pots, Settlement};

pub const MAX_SEATS: usize = 9;
pub const MAX_RAISES: usize = 8;
pub const MAX_SIZES: usize = 4;
pub const MAX_NODES: usize = 262_144;

/// Absolute live bets in increasing order. Oversized and illegal targets are
/// omitted. An exact stack target is legal even for a short raise. `all_in`
/// adds the stack as a target if it isn't already present.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Menu {
    pub to: Vec<u32>,
    pub all_in: bool,
}

impl Menu {
    fn valid_targets(&self, floor: u32) -> bool {
        self.to.len() <= MAX_SIZES
            && self.to.first().is_none_or(|&x| x > floor)
            && self.to.windows(2).all(|p| p[0] < p[1])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    /// Starting stacks before all forced bets. Everyone must cover their posts.
    pub stacks: Vec<u32>,
    /// Heads-up the button posts the small blind. Otherwise the next seat does.
    pub button: usize,
    pub small_blind: u32,
    pub big_blind: u32,
    /// Paid by everyone. This never counts towards a call or raise.
    pub ante: u32,
    /// One menu per raise, starting with the first raise over the blind.
    /// Short raises also consume a menu. Calls and overcalls remain at the cap.
    pub raises: Vec<Menu>,
    /// Turn off to omit voluntary limps where a raise is available.
    pub allow_limps: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    Fold,
    Check,
    /// Includes a limp or a short all-in. See the child's cumulative payments.
    Call,
    /// Street total, including any blind and excluding ante. Also opens postflop.
    RaiseTo(u32),
}

#[derive(Clone, Copy, Debug)]
struct State {
    bets: [u32; MAX_SEATS],
    live: u16,
    active: u16, // Live and still has chips.
    acted: u16,
    price: u32,
    min_raise: u32,
    depth: u8,
    actor: Option<u8>,
    incoming: Option<Action>,
    first: u32,
    count: u8,
}

impl Game {
    fn initial(&self) -> Result<State, &'static str> {
        let n = self.stacks.len();
        if !(2..=MAX_SEATS).contains(&n) || self.button >= n {
            return Err("expected 2–9 seats and a button at the table");
        }
        if self.small_blind == 0 || self.small_blind > self.big_blind {
            return Err("expected positive blinds with small blind at most big blind");
        }
        if self.raises.len() > MAX_RAISES {
            return Err("at most eight raises per line");
        }
        for menu in &self.raises {
            if !menu.valid_targets(self.big_blind) {
                return Err("use up to four increasing raise targets above the big blind");
            }
        }

        let sb = (self.button + usize::from(n > 2)) % n;
        let bb = (sb + 1) % n;
        let mut bets = [0; MAX_SEATS];
        bets[sb] = self.small_blind;
        bets[bb] = self.big_blind;
        let mut active = 0;
        for (i, &stack) in self.stacks.iter().enumerate() {
            if stack == 0 || stack.checked_sub(self.ante).is_none_or(|cap| cap < bets[i]) {
                return Err("each seat needs a positive stack covering its ante and blind");
            }
            if stack - self.ante > bets[i] {
                active |= 1 << i;
            }
        }
        let mut state = State {
            bets,
            live: (1 << n) - 1,
            active,
            acted: 0,
            price: self.big_blind,
            min_raise: self.big_blind,
            depth: 0,
            actor: None,
            incoming: None,
            first: 0,
            count: 0,
        };
        state.advance(bb, n);
        Ok(state)
    }
}

impl State {
    fn advance(&mut self, last: usize, n: usize) {
        // Blinds have not acted. A lone player with chips can only face a call.
        self.actor = (1..=n)
            .map(|i| (last + i) % n)
            .find(|&i| {
                self.active & (1 << i) != 0
                    && (self.bets[i] < self.price
                        || (self.acted & (1 << i) == 0 && self.active.count_ones() > 1))
            })
            .map(|i| i as u8);
    }

    // Each cap includes what the seat has put in on this street.
    fn children<'a>(
        self,
        game: &Game,
        seat: usize,
        menus: &'a [Menu],
        limit: impl Fn(usize) -> u32,
    ) -> impl Iterator<Item = Self> + 'a {
        let n = game.stacks.len();
        let cap = limit(seat);
        self.actions(game, seat, menus, limit)
            .map(move |action| self.play(n, seat, cap, action))
    }

    fn actions<'a>(
        self,
        game: &Game,
        seat: usize,
        menus: &'a [Menu],
        limit: impl Fn(usize) -> u32,
    ) -> impl Iterator<Item = Action> + 'a {
        let n = game.stacks.len();
        let owed = self.price - self.bets[seat];
        let cap = limit(seat);
        // TDA reopening rule. Each seat faces the increase since its own
        // last action, even when several short shoves produced that increase.
        let reopened = self.acted & (1 << seat) == 0 || owed >= self.min_raise;
        let opponent =
            (0..n).any(|i| i != seat && self.live & (1 << i) != 0 && limit(i) > self.price);
        let menu = menus
            .get(self.depth as usize)
            .filter(|_| reopened && opponent);
        let price = self.price;
        let minimum = self.min_raise;
        let mut raises = menu
            .into_iter()
            .flat_map(move |m| {
                let jam = m.all_in && !m.to.contains(&cap);
                m.to.iter().copied().chain(jam.then_some(cap))
            })
            .filter(move |&to| to > price && to <= cap && (to == cap || to - price >= minimum))
            .peekable();
        let limp = self.depth == 0 && cap > price && raises.peek().is_some();
        let passive = if owed == 0 {
            Some(Action::Check)
        } else if game.allow_limps || !limp {
            Some(Action::Call)
        } else {
            None
        };
        (owed > 0)
            .then_some(Action::Fold)
            .into_iter()
            .chain(passive)
            .chain(raises.map(Action::RaiseTo))
    }

    fn play(mut self, n: usize, seat: usize, cap: u32, action: Action) -> Self {
        let bit = 1 << seat;
        match action {
            Action::Fold => self.live &= !bit,
            Action::Check => {}
            Action::Call => self.bets[seat] = cap.min(self.price),
            Action::RaiseTo(to) => {
                self.bets[seat] = to;
                self.min_raise = self.min_raise.max(to - self.price);
                self.price = to;
                self.depth += 1;
            }
        }
        self.acted |= bit;
        if action == Action::Fold || self.bets[seat] == cap {
            self.active &= !bit;
        }
        self.advance(seat, n);
        self.incoming = Some(action);
        self
    }
}

fn check_budget(max_nodes: usize) -> Result<(), &'static str> {
    if !(1..=MAX_NODES).contains(&max_nodes) {
        return Err("node budget must be between 1 and 262144");
    }
    Ok(())
}

fn append_children<T>(
    nodes: &mut Vec<T>,
    children: impl Iterator<Item = T>,
    max_nodes: usize,
    limit_error: &'static str,
    allocation_error: &'static str,
) -> Result<(u32, u8), &'static str> {
    let first = nodes.len();
    for child in children {
        if nodes.len() == max_nodes {
            return Err(limit_error);
        }
        if nodes.len() == nodes.capacity() {
            let growth = nodes.len().min(max_nodes - nodes.len());
            nodes
                .try_reserve_exact(growth)
                .map_err(|_| allocation_error)?;
        }
        nodes.push(child);
    }
    Ok((first as u32, (nodes.len() - first) as u8))
}

/// Complete, immutable tree with contiguous children in action order.
#[derive(Debug)]
pub struct Tree {
    states: Vec<State>,
    stacks: Vec<u32>,
    seats: usize,
    ante: u32,
    button: usize,
}

/// A cheap cursor into one tree. No allocations while walking or settling.
#[derive(Clone, Copy, Debug)]
pub struct Node<'a> {
    tree: &'a Tree,
    index: usize,
}

impl Tree {
    /// A budget of 1 through [MAX_NODES] includes the root and terminals.
    /// Exceeding it fails the build. At most seven choices per node and
    /// 9 × (8 + 1) actions per line.
    pub fn new(game: &Game, max_nodes: usize) -> Result<Self, &'static str> {
        check_budget(max_nodes)?;
        let mut states = vec![game.initial()?];
        let mut index = 0;
        while index < states.len() {
            let state = states[index];
            if let Some(actor) = state.actor {
                let children = state.children(game, actor as usize, &game.raises, |i| {
                    game.stacks[i] - game.ante
                });
                (states[index].first, states[index].count) = append_children(
                    &mut states,
                    children,
                    max_nodes,
                    "preflop tree exceeds node budget",
                    "cannot allocate preflop tree",
                )?;
            }
            index += 1;
        }
        Ok(Self {
            states,
            stacks: game.stacks.clone(),
            seats: game.stacks.len(),
            ante: game.ante,
            button: game.button,
        })
    }

    pub fn root(&self) -> Node<'_> {
        Node {
            tree: self,
            index: 0,
        }
    }

    pub fn node_count(&self) -> usize {
        self.states.len()
    }

    pub fn node(&self, index: usize) -> Option<Node<'_>> {
        (index < self.states.len()).then_some(Node { tree: self, index })
    }

    pub fn replay(&self, line: &[(usize, Action)]) -> Result<Node<'_>, &'static str> {
        line.iter()
            .try_fold(self.root(), |node, &(seat, action)| node.play(seat, action))
    }
}

impl<'a> Node<'a> {
    fn state(self) -> &'a State {
        &self.tree.states[self.index]
    }

    /// Stable within this tree. Children have larger indices than their parent.
    pub fn index(self) -> usize {
        self.index
    }

    /// None once betting has closed or the hand is uncontested.
    pub fn actor(self) -> Option<usize> {
        self.state().actor.map(usize::from)
    }

    /// Amounts committed by seat, including chips put in before folding. Excludes ante.
    pub fn bets(self) -> &'a [u32] {
        &self.state().bets[..self.tree.seats]
    }

    /// Bit i is set for a seat still in the hand, including all-ins.
    pub fn live_mask(self) -> u16 {
        self.state().live
    }

    pub fn choices(self) -> impl ExactSizeIterator<Item = (Action, Self)> {
        let state = self.state();
        let first = state.first as usize;
        (first..first + state.count as usize).map(move |index| {
            let child = Self {
                tree: self.tree,
                index,
            };
            (child.state().incoming.expect("non-root edge"), child)
        })
    }

    pub fn play(self, seat: usize, action: Action) -> Result<Self, &'static str> {
        if self.actor() != Some(seat) {
            return Err("seat is not next to act");
        }
        self.choices()
            .find(|&(a, _)| a == action)
            .map(|(_, child)| child)
            .ok_or("action unavailable at this node")
    }
}

#[cfg(test)]
#[test]
fn short_shoves_reopen_only_for_the_seat_facing_a_full_raise() -> Result<(), &'static str> {
    use Action::*;
    let game = Game {
        stacks: vec![20, 8, 20, 10],
        button: 1,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: [6, 8, 10, 14]
            .into_iter()
            .map(|to| Menu {
                to: vec![to],
                all_in: false,
            })
            .collect(),
        allow_limps: true,
    };
    let tree = Tree::new(&game, 1_000)?;
    let opener = tree.replay(&[
        (0, RaiseTo(6)),
        (1, RaiseTo(8)),
        (2, Call),
        (3, RaiseTo(10)),
    ])?;
    opener.play(0, RaiseTo(14))?;
    let caller = opener.play(0, Call)?;
    assert!(caller.play(2, RaiseTo(14)).is_err());
    caller.play(2, Call)?;
    Ok(())
}
