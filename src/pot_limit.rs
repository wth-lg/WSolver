//! Heads-up pot-limit betting for Hold'em or Omaha high, without rake.
//! Amounts are whole ticks. For posted blinds use [preflop]. In the postflop
//! [Tree], seat 0 is out of position (OOP), seat 1 is in position (IP).
//! Start before either seat has acted on the first street.
//! A [Node] represents the same action prefix on every compatible runout.
//! Use only the first [Node::board_len] public cards at a decision and deal
//! through the river before ranking a showdown, including a called all-in.

mod build;
pub mod preflop;

use std::cmp::Ordering;

pub use crate::postflop::Street;
pub use crate::table::{MAX_NODES, MAX_RAISES, MAX_SIZES};

/// Up to [MAX_SIZES] integer percentages in 1..=100, in any order.
/// An opening sizes the bet against the current pot. A raise sizes the
/// increment against the pot after calling. Round down, cap at the actor's
/// remaining stack, then omit zero and subminimum non-all-ins. Equal sizes
/// merge. `all_in` adds the stack only when it fits the pot limit.
#[derive(Clone, Debug, Default)]
pub struct Menu {
    pub percent: Vec<u8>,
    pub all_in: bool,
}

/// Each pair is in OOP, IP order. An opening uses no raise depth.
/// Each raise, even a short all-in, consumes one of at most [MAX_RAISES].
/// Two empty opening menus skip the street. With only an IP opening menu
/// there is an explicit OOP check. The same raise menus apply at every
/// depth. A player facing an all-in can only fold or call.
#[derive(Clone, Debug, Default)]
pub struct Round {
    pub open: [Menu; 2],
    pub raise: [Menu; 2],
    pub max_raises: u8,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub start: Street,
    /// Already in the middle and contested by both seats.
    pub pot: u32,
    /// Chips behind at the start, OOP then IP.
    pub stacks: [u32; 2],
    /// Minimum opening on each street. Each full bet or raise sets the
    /// next minimum increment to the amount it increased the price.
    pub min_bet: u32,
    pub flop: Round,
    pub turn: Round,
    pub river: Round,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Check,
    Fold,
    /// Extra ticks paid, possibly a short all-in.
    Call(u32),
    Bet(u32),
    /// Total commitment on this street, including earlier payments.
    RaiseTo(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Decision(usize),
    Fold { folder: usize },
    Showdown,
}

#[derive(Clone, Copy, Debug)]
struct State {
    street: Street,
    kind: Kind,
    paid: [u32; 2],
    bets: [u32; 2],
    minimum: u32,
    raises: u8,
}

#[derive(Debug)]
struct Entry {
    state: State,
    incoming: Option<Action>,
    children: std::ops::Range<usize>,
}

/// One bounded arena. Each parent's children are contiguous and follow it.
#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Entry>,
    pot: u32,
    stacks: [u32; 2],
}

/// A cursor into an immutable [Tree]. Navigation and settlement allocate nothing.
#[derive(Clone, Copy, Debug)]
pub struct Node<'a> {
    tree: &'a Tree,
    index: usize,
}

impl Tree {
    pub fn root(&self) -> Node<'_> {
        Node {
            tree: self,
            index: 0,
        }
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
    fn state(self) -> &'a State {
        &self.tree.nodes[self.index].state
    }

    pub fn index(self) -> usize {
        self.index
    }

    pub fn kind(self) -> Kind {
        self.state().kind
    }

    /// Terminals retain the street where betting ended.
    pub fn street(self) -> Street {
        self.state().street
    }

    pub fn board_len(self) -> usize {
        match self.street() {
            Street::Flop => 3,
            Street::Turn => 4,
            Street::River => 5,
        }
    }

    /// Street payments reset when a new betting round begins.
    pub fn bets(self) -> [u32; 2] {
        self.state().bets
    }

    /// All ticks paid since the start of the spot, including unmatched bets.
    pub fn committed(self) -> [u32; 2] {
        self.state().paid
    }

    pub fn behind(self) -> [u32; 2] {
        std::array::from_fn(|i| self.tree.stacks[i] - self.committed()[i])
    }

    /// Includes all payments until settlement returns any excess.
    pub fn pot(self) -> u32 {
        self.tree.pot + self.committed().iter().sum::<u32>()
    }

    /// Check or fold first, then call if facing a bet, then increasing sizes.
    pub fn choices(self) -> impl ExactSizeIterator<Item = (Action, Self)> {
        self.tree.nodes[self.index]
            .children
            .clone()
            .map(move |index| {
                let action = self.tree.nodes[index].incoming.expect("non-root edge");
                (action, Self { index, ..self })
            })
    }

    /// Existing wager at this whole percentage of the pot, after calling
    /// when facing a bet. Returns None outside 1..=100, at a terminal, or
    /// when no legal choice has that price. A price may match more than
    /// one percentage because bets round down and stop at the stack.
    pub fn wager(self, percent: u8) -> Option<Action> {
        let Kind::Decision(seat) = self.kind() else {
            return None;
        };
        if !(1..=100).contains(&percent) {
            return None;
        }
        let bets = self.bets();
        let price = bets[1 - seat];
        let call = price - bets[seat];
        let stack = self.behind()[seat].checked_sub(call)?;
        let by = build::amount(self.pot() + call, stack, percent);
        let wanted = if price == 0 {
            Action::Bet(by)
        } else {
            Action::RaiseTo(price + by)
        };
        self.choices()
            .any(|(action, _)| action == wanted)
            .then_some(wanted)
    }

    pub fn play(self, seat: usize, action: Action) -> Result<Self, &'static str> {
        if self.kind() != Kind::Decision(seat) {
            return Err("seat is not next to act");
        }
        self.choices()
            .find(|&(a, _)| a == action)
            .map(|(_, child)| child)
            .ok_or("action unavailable at this node")
    }

    /// Net ticks from the start, OOP then IP. Pass the comparison of OOP's
    /// final strength with IP's (Greater wins for OOP). Folds ignore it.
    /// Unmatched chips return to their owner. OOP gets the odd tick on ties.
    pub fn net(self, oop_vs_ip: Ordering) -> Result<[i64; 2], &'static str> {
        let winner = match self.kind() {
            Kind::Decision(_) => return Err("betting is still open"),
            Kind::Fold { folder: 0 } => Ordering::Less,
            Kind::Fold { .. } => Ordering::Greater,
            Kind::Showdown => oop_vs_ip,
        };
        let [a, b] = self.committed();
        let matched = i64::from(a.min(b));
        let pot = i64::from(self.tree.pot);
        Ok(match winner {
            Ordering::Greater => [pot + matched, -matched],
            Ordering::Less => [-matched, pot + matched],
            Ordering::Equal => [pot - pot / 2, pot / 2],
        })
    }
}
#[test]
fn pot_reraise_and_short_call() -> Result<(), &'static str> {
    use Action::*;
    let pot = Menu {
        percent: vec![100],
        all_in: false,
    };
    let game = Game {
        start: Street::Flop,
        pot: 10,
        stacks: [200, 70],
        min_bet: 2,
        flop: Round {
            open: [pot.clone(), Menu::default()],
            raise: [pot.clone(), pot],
            max_raises: 2,
        },
        turn: Round::default(),
        river: Round::default(),
    };
    let tree = Tree::new(&game, 32)?;
    let facing = tree.replay(&[(0, Bet(10)), (1, RaiseTo(40))])?;
    assert_eq!(facing.play(0, Call(30))?.pot(), 90);
    let reply = facing.play(0, RaiseTo(130))?;
    assert_eq!(reply.committed(), [130, 40]);
    assert_eq!(reply.play(1, Fold)?.net(Ordering::Less)?, [50, -40]);
    assert_eq!(reply.play(1, Call(30))?.net(Ordering::Less)?, [-70, 80]);
    Ok(())
}
