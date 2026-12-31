//! Public Hold'em betting from the blinds or a [Start] through the river.
//! All amounts use one integer tick. The tree contains no cards. A strategy can key a decision
//! by [Node::index], the actor's hand and the first [Node::board_len] public
//! cards. Deal any remaining board cards before ranking a contested showdown.
//!
//! Seats run clockwise from zero. All seats cover the ante and any blind.
//! After preflop, action starts clockwise left of the button among live seats
//! with chips. Checks retain the opening menu. A full opening must reach the
//! big blind. A raise must increase the price by at least the last full
//! increment. Only an all-in can fall short. Several short all-ins can reopen
//! betting for a seat facing a full increment since its own last action.
//! Checks are free. Folding requires a price to call. Calls pay up to the
//! remaining stack. Raising requires a live opponent with chips beyond the
//! current price. A lone seat with chips can only call or fold if still owing.
//!
//! [Poker TDA rules](https://www.pokertda.com/view-poker-tda-rules/) on odd
//! chips, side pots, raise amounts and reopening (2026 rules 21, 23, 45 and 49)
//! inform these rules. Play is restricted to the menus, with no rake or ICM.

mod board;
mod button;
mod sizes;

pub use board::Start;
pub use sizes::{Level, Size, Sizes};

use super::{
    Action, Game, MAX_RAISES, MAX_SEATS, Menu, Pots, Settlement, State, append_children,
    check_budget,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

/// Up to eight levels per street, starting with the opening bet. Each
/// [Action::RaiseTo] sets the seat's total for this street. Short all-ins
/// consume a level too. Each [Menu] accepts up to four strictly increasing
/// positive targets and an optional all-in. Illegal targets are skipped.
/// Calls remain available when levels run out. An empty street list checks
/// through to the next configured street without adding nodes.
#[derive(Clone, Debug, Default)]
pub struct Postflop {
    pub flop: Vec<Menu>,
    pub turn: Vec<Menu>,
    pub river: Vec<Menu>,
}

impl Postflop {
    fn rounds(&self) -> [(Street, &[Menu]); 3] {
        [
            (Street::Flop, &self.flop),
            (Street::Turn, &self.turn),
            (Street::River, &self.river),
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct Position {
    round: State,
    street: Street,
    committed: [u32; MAX_SEATS],
}

impl Position {
    fn next_round(&mut self, game: &Game, post: &Postflop) {
        let round = &mut self.round;
        if round.actor.is_some() || round.active.count_ones() < 2 {
            return;
        }
        if let Some((street, _)) = post
            .rounds()
            .into_iter()
            .find(|(s, menus)| *s > self.street && !menus.is_empty())
        {
            self.street = street;
            round.bets.fill(0);
            round.acted = 0;
            round.price = 0;
            round.min_raise = game.big_blind;
            round.depth = 0;
            round.advance(game.button, game.stacks.len());
        }
    }

    fn children<'a>(
        self,
        game: &'a Game,
        post: &'a Postflop,
        seat: usize,
    ) -> impl Iterator<Item = Self> + 'a {
        let menus = match self.street {
            Street::Preflop => &game.raises,
            Street::Flop => &post.flop,
            Street::Turn => &post.turn,
            Street::River => &post.river,
        };
        // Only chips paid before this street reduce its maximum target.
        let cap = move |i: usize| game.stacks[i] - (self.committed[i] - self.round.bets[i]);
        self.round
            .children(game, seat, menus, cap)
            .map(move |round| {
                let mut child = Self { round, ..self };
                // The legal target is bounded by cap, so this fits the original stack.
                child.committed[seat] += round.bets[seat] - self.round.bets[seat];
                child.next_round(game, post);
                child
            })
    }
}

/// One node per betting prefix, independent of the runout.
#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Position>,
    pub(super) stacks: Box<[u32]>,
    button: usize,
    starting_pot: u32,
}

/// A cursor with allocation-free navigation and settlement.
#[derive(Clone, Copy, Debug)]
pub struct Node<'a> {
    tree: &'a Tree,
    index: usize,
}

enum Entry<'a> {
    Blinds,
    Board(Street, u32, Option<&'a Sizes>),
    AfterPreflop(&'a [(usize, Action)]),
    StreetStart(Street, &'a [(usize, Action)], Option<&'a Sizes>),
    Button,
}

impl Tree {
    /// The whole tree, including root and terminals, must fit in 1 through
    /// [super::MAX_NODES] nodes. Preflop uses [Game] unchanged. Each street
    /// has at most nine passes over the seats (initial price plus eight
    /// increases), with at most seven choices per decision.
    pub fn new(game: &Game, post: &Postflop, max_nodes: usize) -> Result<Self, &'static str> {
        Self::build(game, post, Entry::Blinds, max_nodes)
    }

    /// Replay a complete preflop line and build only the betting tree that follows.
    /// The line must leave a decision on the first configured postflop street.
    /// Node zero is that decision. [Self::replay] takes actions from there, and
    /// [Self::new]'s node budget applies only to this subtree.
    ///
    /// Chips and prize changes remain relative to stacks before antes and blinds.
    /// Replay computes no line probability. For training, supply a normalized
    /// joint distribution of complete deals conditional on the line and known
    /// board, including the private cards of folded seats.
    ///
    /// ```
    /// use wsolver::table::{Action::*, Game, Menu, streets::{Postflop, Tree}};
    /// let game = Game {
    ///     stacks: vec![12, 8, 15], button: 0, small_blind: 1, big_blind: 2, ante: 1,
    ///     raises: vec![Menu { to: vec![4], all_in: false }], allow_limps: true,
    /// };
    /// let post = Postflop { turn: vec![Menu::default()], ..Postflop::default() };
    /// let line = [(0, RaiseTo(4)), (1, Fold), (2, Call)];
    /// let tree = Tree::after_preflop(&game, &post, &line, 3)?;
    /// assert_eq!(tree.root().committed(), &[5, 2, 5]);
    /// let end = tree.replay(&[(2, Check), (0, Check)])?;
    /// assert_eq!(&end.settle(&[3, 9, 1])?.net[..3], &[7, -2, -5]);
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn after_preflop(
        game: &Game,
        post: &Postflop,
        line: &[(usize, Action)],
        max_nodes: usize,
    ) -> Result<Self, &'static str> {
        Self::build(game, post, Entry::AfterPreflop(line), max_nodes)
    }

    /// Begin at the first decision of a particular postflop round. Replay
    /// the complete earlier history using the supplied menus. As in [Tree::new],
    /// a round with no menu checks through without any actions in the history.
    /// Only the requested subtree counts against the node budget.
    ///
    /// The caller must still condition private hand weights on the history
    /// and remove cards exposed before this round. This method builds only
    /// the public betting tree.
    pub fn at_street(
        game: &Game,
        post: &Postflop,
        line: &[(usize, Action)],
        target: Street,
        max_nodes: usize,
    ) -> Result<Self, &'static str> {
        if !post
            .rounds()
            .iter()
            .any(|(s, menus)| *s == target && !menus.is_empty())
        {
            return Err("choose a configured postflop street");
        }
        Self::build(
            game,
            post,
            Entry::StreetStart(target, line, None),
            max_nodes,
        )
    }

    fn build(
        game: &Game,
        post: &Postflop,
        entry: Entry<'_>,
        max_nodes: usize,
    ) -> Result<Self, &'static str> {
        check_budget(max_nodes)?;
        for (_, menus) in post.rounds() {
            if menus.len() > MAX_RAISES {
                return Err("at most eight betting levels per postflop street");
            }
            if menus.iter().any(|m| !m.valid_targets(0)) {
                return Err("use up to four increasing positive targets per postflop level");
            }
        }
        let seats = game.stacks.len();
        let (mut root, starting_pot) = if let Entry::Board(street, pot, _) = entry {
            (board::root(game, post, street), pot)
        } else {
            let round = game.initial()?;
            let mut committed = [0; MAX_SEATS];
            for (i, paid) in committed[..seats].iter_mut().enumerate() {
                *paid = game.ante + round.bets[i];
            }
            (
                Position {
                    round,
                    street: Street::Preflop,
                    committed,
                },
                0,
            )
        };
        let line: &[_] = match entry {
            Entry::Blinds | Entry::Board(..) => &[],
            Entry::AfterPreflop(line) | Entry::StreetStart(_, line, _) => line,
            Entry::Button => &button::FOLDS,
        };
        let sizes = match entry {
            Entry::Board(_, _, s) | Entry::StreetStart(_, _, s) => s,
            _ => None,
        };
        // Resolution edits only the current menu. Lengths determine
        // transitions, so all streets share a single scratch template.
        let mut resolved = sizes.map(|_| post.clone()).unwrap_or_default();
        for &(seat, action) in line {
            if let Entry::StreetStart(target, ..) = entry {
                if root.street >= target || root.round.actor.is_none() {
                    return Err("line goes past the requested street or end of betting");
                }
            } else if root.street != Street::Preflop || root.round.actor.is_none() {
                return Err("line continues after preflop betting ended");
            }
            if root.round.actor.map(usize::from) != Some(seat) {
                return Err("seat is not next to act");
            }
            let post = if let Some(sizes) = sizes
                && root.street != Street::Preflop
            {
                sizes.resolve(&mut resolved, root, seat, starting_pot, game.stacks[seat]);
                &resolved
            } else {
                post
            };
            root = root
                .children(game, post, seat)
                .find(|child| child.round.incoming == Some(action))
                .ok_or("action unavailable at this node")?;
        }
        if let Entry::StreetStart(target, ..) = entry
            && (root.street != target || root.round.actor.is_none())
        {
            return Err("line does not reach the requested street");
        }
        if matches!(entry, Entry::AfterPreflop(_)) {
            if root.round.actor.is_none() {
                return Err("line leaves no postflop decision");
            }
            if root.street == Street::Preflop {
                return Err("preflop line is incomplete");
            }
        }
        let mut nodes = vec![root];
        let mut index = 0;
        while index < nodes.len() {
            let position = nodes[index];
            if let Some(seat) = position.round.actor {
                let flop;
                let post = if let Some(sizes) = sizes {
                    sizes.resolve(
                        &mut resolved,
                        position,
                        seat as usize,
                        starting_pot,
                        game.stacks[seat as usize],
                    );
                    &resolved
                } else if matches!(entry, Entry::Button)
                    && position.street == Street::Flop
                    && position.round.price == 0
                {
                    flop = button::half_pot(&position.committed)?;
                    &flop
                } else {
                    post
                };
                let children = position.children(game, post, seat as usize);
                (nodes[index].round.first, nodes[index].round.count) = append_children(
                    &mut nodes,
                    children,
                    max_nodes,
                    "betting tree exceeds node budget",
                    "cannot allocate betting tree",
                )?;
            }
            index += 1;
        }
        Ok(Self {
            nodes,
            stacks: game.stacks.clone().into_boxed_slice(),
            button: game.button,
            starting_pot,
        })
    }

    pub fn root(&self) -> Node<'_> {
        Node {
            tree: self,
            index: 0,
        }
    }

    pub(crate) fn storage_bytes(&self) -> usize {
        self.nodes.capacity() * size_of::<Position>() + size_of_val(&*self.stacks)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn node(&self, index: usize) -> Option<Node<'_>> {
        (index < self.nodes.len()).then_some(Node { tree: self, index })
    }

    pub fn replay(&self, line: &[(usize, Action)]) -> Result<Node<'_>, &'static str> {
        line.iter()
            .try_fold(self.root(), |node, &(seat, action)| node.play(seat, action))
    }
}

impl<'a> Node<'a> {
    fn position(self) -> &'a Position {
        &self.tree.nodes[self.index]
    }

    /// Stable within this tree. Every child follows its parent.
    pub fn index(self) -> usize {
        self.index
    }

    /// The current betting round. Terminals retain the last betting street.
    pub fn street(self) -> Street {
        self.position().street
    }

    /// Number of board cards visible on this betting street.
    pub fn board_len(self) -> usize {
        match self.street() {
            Street::Preflop => 0,
            Street::Flop => 3,
            Street::Turn => 4,
            Street::River => 5,
        }
    }

    /// None at a terminal, including a forced runout.
    pub fn actor(self) -> Option<usize> {
        self.position().round.actor.map(usize::from)
    }

    /// Bit i denotes a seat still in the hand, including all-ins.
    pub fn live_mask(self) -> u16 {
        self.position().round.live
    }

    /// Current street only. These reset as soon as a new street begins.
    pub fn bets(self) -> &'a [u32] {
        &self.position().round.bets[..self.tree.stacks.len()]
    }

    /// All payments to date including antes, folded money and unmatched bets.
    /// Subtract parent from child to find the exact price paid across a transition.
    pub fn committed(self) -> &'a [u32] {
        &self.position().committed[..self.tree.stacks.len()]
    }

    pub fn choices(self) -> impl ExactSizeIterator<Item = (Action, Self)> {
        let state = &self.position().round;
        let first = state.first as usize;
        (first..first + state.count as usize).map(move |index| {
            let child = Self {
                tree: self.tree,
                index,
            };
            (
                child.position().round.incoming.expect("non-root edge"),
                child,
            )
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

    /// Main and side pots before the showdown, excluding uncalled money.
    /// Returns None until betting is complete.
    pub fn pots(self) -> Option<Pots> {
        Pots::at(
            &self.position().round,
            self.committed(),
            0,
            self.tree.starting_pot,
        )
    }

    /// Supply final strengths in seat order, higher wins. Folded values are
    /// ignored. Split pots separately with odd ticks clockwise left of the
    /// button. Payouts include any uncalled return. Use [Settlement::net] for
    /// gains relative to the starting stacks. These sum to [Tree::starting_pot].
    pub fn settle<T: Ord>(self, strengths: &[T]) -> Result<Settlement, &'static str> {
        Settlement::from_bets(
            &self.position().round,
            self.committed(),
            0,
            self.tree.starting_pot,
            self.tree.button,
            strengths,
        )
    }
}

#[cfg(test)]
#[test]
fn short_flop_raises_and_a_checked_through_turn() -> Result<(), &'static str> {
    use Action::*;
    let game = Game {
        stacks: vec![24, 10, 24, 12],
        button: 3,
        small_blind: 1,
        big_blind: 2,
        ante: 2,
        raises: vec![],
        allow_limps: true,
    };
    let post = Postflop {
        flop: [4, 6, 8, 12]
            .map(|to| Menu {
                to: vec![to],
                all_in: false,
            })
            .into(),
        turn: vec![],
        river: vec![Menu {
            to: vec![],
            all_in: true,
        }],
    };
    let tree = Tree::new(&game, &post, 10_000)?;
    let opener = tree.replay(&[
        (2, Call),
        (3, Call),
        (0, Call),
        (1, Check),
        (0, RaiseTo(4)),
        (1, RaiseTo(6)),
        (2, Call),
        (3, RaiseTo(8)),
    ])?;
    // The bettor faces a full four-tick increment. The caller faces only two.
    opener.play(0, RaiseTo(12))?;
    let caller = opener.play(0, Call)?;
    assert!(caller.play(2, RaiseTo(12)).is_err());
    let river = caller.play(2, Call)?;
    assert_eq!((river.street(), river.actor()), (Street::River, Some(0)));
    assert_eq!(river.bets(), &[0; 4]);
    assert_eq!(river.committed(), &[12, 10, 12, 12]);
    let end = river.play(0, RaiseTo(12))?.play(2, Call)?;
    assert_eq!(&end.settle(&[1, 3, 2, 2])?.net[..4], &[-24, 30, 3, -9]);
    Ok(())
}
