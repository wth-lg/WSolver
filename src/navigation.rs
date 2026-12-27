//! Exact action paths on the first street of a heads-up spot.
//!
//! Build a [Tree] to inspect legal choices without training. [Tree::solve]
//! asks for every decision in one solve. Decision indices match solution
//! node indices within that solve. Keep the canonical line for later lookup.

use crate::{Solution, Spot};
use chop_solver::{
    cards::parse_board,
    range::parse_range,
    tree::{Builder, NO_CARD, Node, Street},
};

pub use chop_solver::tree::{Action, Kind};

/// The engine can report at most this many decisions per solve.
pub const MAX_DECISIONS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Next {
    /// Index in [Tree::decisions].
    Decision(usize),
    Fold,
    /// Includes called shoves on earlier streets.
    Showdown,
    /// A card can be dealt with these chips in the pot and behind per player.
    Deal {
        pot: f32,
        stack: f32,
    },
}

#[derive(Debug)]
pub struct Choice {
    /// Append this exact token to the decision line. Shoves use "allin".
    pub key: String,
    /// Native chip amount committed on this street after acting (raise-to).
    pub action: Action,
    pub next: Next,
}

#[derive(Debug)]
pub struct Decision {
    /// Empty at the root. Sized keys use round-trip chip amounts.
    pub line: Vec<String>,
    /// 0 for out of position, 1 for in position.
    pub player: usize,
    /// Order matches the strategy columns in a native node report.
    pub choices: Vec<Choice>,
}

impl Decision {
    /// Reject a missing step instead of picking a nearby size.
    pub fn choice(&self, key: &str) -> Result<&Choice, String> {
        self.choices
            .iter()
            .find(|c| c.key == key)
            .ok_or_else(|| format!("off-tree action {key:?} after {:?}", self.line))
    }
}

#[derive(Debug)]
pub struct Tree {
    spot: Spot,
    decisions: Vec<Decision>,
}

impl Tree {
    /// Start at the top of a street. Existing report lines and locks must
    /// name exact starting-street decisions. Reports expand to the whole street.
    /// Future cards and the full solve budget are checked by [Tree::solve].
    pub fn new(mut spot: Spot) -> Result<Self, String> {
        if !spot.after.is_empty() {
            return Err("navigation requires a street start without an after line".into());
        }
        crate::check_memory(spot.max_memory_mb)?;
        spot.validate()?;
        let board = parse_board(&spot.board)?;
        let street = Street::of(board.len()).ok_or("expected a flop, turn or river")?;
        if (street == Street::Flop) != spot.flop.is_some()
            || (street != Street::River && spot.turn.is_none())
        {
            return Err("provide a menu for each street starting with the board".into());
        }
        if (street == Street::River && spot.river.donk.is_some())
            || (street != Street::Flop && spot.turn.as_ref().is_some_and(|m| m.donk.is_some()))
        {
            return Err("donk sizes require a later street".into());
        }
        let oop = parse_range(&spot.oop_range, &board)?;
        let ip = parse_range(&spot.ip_range, &board)?;
        if !oop.iter().any(|a| {
            ip.iter()
                .any(|b| !a.overlaps(b) && a.weight * b.weight > 0.)
        }) {
            return Err("no pair of hands can be dealt together on this board".into());
        }

        // Only the root board slot is visited. Cap the native builder before
        // it expands a wide raise menu, even for a large solve budget.
        let deals = vec![vec![]; NO_CARD + 1];
        let budget = spot.max_memory_mb;
        spot.max_memory_mb = 1;
        let mut builder = Builder::new(&spot, street, [1, 1], &deals);
        let root = builder.build();
        if builder.over_budget {
            return Err(TOO_WIDE.into());
        }
        spot.max_memory_mb = budget;
        let mut tree = Self {
            spot,
            decisions: Vec::new(),
        };
        tree.visit(&root, vec![], false)?;
        for line in &tree.spot.lines {
            tree.decision(line)?;
        }
        for lock in &tree.spot.locks {
            let node = tree
                .decision(&lock.line)
                .map_err(|e| format!("locks must be on the starting street: {e}"))?;
            for key in lock.strategy.keys() {
                node.choice(key)?;
            }
        }
        tree.spot.lines = tree.decisions.iter().map(|d| d.line.clone()).collect();
        Ok(tree)
    }

    /// Native spot with every decision requested in traversal order.
    pub fn spot(&self) -> &Spot {
        &self.spot
    }

    /// Root first, then children in native action order.
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }

    /// Resolve a canonical path to a decision. An empty line names the root.
    pub fn decision(&self, line: &[impl AsRef<str>]) -> Result<&Decision, String> {
        let mut node = &self.decisions[0];
        for step in line {
            let choice = node.choice(step.as_ref())?;
            let Next::Decision(child) = choice.next else {
                return Err(format!("{} ends the street", choice.key));
            };
            node = &self.decisions[child];
        }
        Ok(node)
    }

    fn visit(
        &mut self,
        node: &Node,
        line: Vec<String>,
        facing_shove: bool,
    ) -> Result<usize, String> {
        let Node::Decision {
            player,
            actions,
            children,
            ..
        } = node
        else {
            return Err("expected a betting decision".into());
        };
        let index = self.decisions.len();
        if index == MAX_DECISIONS {
            return Err(TOO_WIDE.into());
        }
        self.decisions.push(Decision {
            line,
            player: *player as usize,
            choices: Vec::new(),
        });
        for (&action, child) in actions.iter().zip(children) {
            let key = match action.kind {
                Kind::Bet => format!("bet:{}", action.amount),
                Kind::Raise => format!("raise:{}", action.amount),
                Kind::AllIn => "allin".into(),
                Kind::Fold => "fold".into(),
                Kind::Call => "call".into(),
                Kind::Check => "check".into(),
            };
            let next = match child {
                Node::Decision { .. } => {
                    let mut line = self.decisions[index].line.clone();
                    line.push(key.clone());
                    Next::Decision(self.visit(child, line, action.kind == Kind::AllIn)?)
                }
                Node::Fold { .. } => Next::Fold,
                Node::Showdown { .. } => Next::Showdown,
                Node::Chance { .. } if facing_shove => Next::Showdown,
                Node::Chance { .. } => Next::Deal {
                    pot: self.spot.pot + action.amount + action.amount,
                    stack: self.spot.stack - action.amount,
                },
            };
            self.decisions[index]
                .choices
                .push(Choice { key, action, next });
        }
        Ok(index)
    }

    /// Train once and keep the reports paired with their source tree.
    pub fn solve(self) -> Result<Solved, String> {
        let solution = crate::solve(self.spot.clone())?;
        if solution.nodes.len() != self.decisions.len()
            || solution
                .nodes
                .iter()
                .zip(&self.decisions)
                .any(|(report, node)| {
                    report.line != node.line
                        || report.player != node.player
                        || !report
                            .actions
                            .iter()
                            .eq(node.choices.iter().map(|c| &c.action))
                })
        {
            return Err("solution reports do not match the legal actions".into());
        }
        Ok(Solved {
            tree: self,
            solution,
        })
    }
}

const TOO_WIDE: &str = "street exceeds 64 decisions, reduce bet sizes or the raise cap";

/// A completed solve with exactly one report per decision.
#[derive(Debug)]
pub struct Solved {
    tree: Tree,
    solution: Solution,
}

impl Solved {
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    pub fn solution(&self) -> &Solution {
        &self.solution
    }
}
