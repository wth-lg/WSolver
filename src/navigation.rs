//! Exact action paths on the first street of a heads-up spot.
//!
//! Build a [Tree] to inspect legal choices without training. [Tree::solve]
//! and [Tree::solve_compact] each report the full street. Decision indices match solution
//! node indices within that solve. Keep the canonical line for later lookup.

use crate::{Estimate, Solution, Spot};
use chop_solver::{
    cards::{Card, card_name, parse_board},
    range::{Combo, parse_range},
    spot::Menu,
    tree::{Builder, NO_CARD, Node, Street},
};

pub use chop_solver::tree::{Action, Kind};

mod compact;
pub mod distribution;
mod native;
pub mod response;
pub mod restrict;
pub(crate) mod snapshot;
#[cfg(target_os = "macos")]
pub use compact::local;
pub use compact::{CompactInfo, CompactSession, CompactStep, Method};
pub use snapshot::MAX_SNAPSHOT_BYTES;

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

#[derive(Clone, Debug)]
pub struct Choice {
    /// Strategy column in the matching report.
    pub column: usize,
    /// Append this exact token to the decision line. Shoves use "allin".
    pub key: String,
    /// Native chip amount committed on this street after acting (raise-to).
    pub action: Action,
    pub next: Next,
}

#[derive(Clone, Debug)]
pub struct Decision {
    /// Index in the tree and in the matching solution reports.
    pub index: usize,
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
        // Even "raise:" plus the decimal expansion of a subnormal f32 fits
        // in 64 bytes. Never echo an unbounded token into the error.
        if key.len() > 64 {
            return Err("off-tree action key is too long".into());
        }
        self.choices
            .iter()
            .find(|c| c.key == key)
            .ok_or_else(|| format!("off-tree action {key:?} after {:?}", self.line))
    }
}

#[derive(Clone, Debug)]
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
            index,
            line,
            player: *player as usize,
            choices: Vec::new(),
        });
        for (column, (&action, child)) in actions.iter().zip(children).enumerate() {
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
                // The native tree also runs out the board at or below its
                // 0.001-chip minimum, even after two forced checks.
                Node::Chance { .. } if facing_shove || self.spot.stack <= 1e-3 => Next::Showdown,
                Node::Chance { .. } => Next::Deal {
                    pot: self.spot.pot + action.amount + action.amount,
                    stack: self.spot.stack - action.amount,
                },
            };
            self.decisions[index].choices.push(Choice {
                column,
                key,
                action,
                next,
            });
        }
        Ok(index)
    }

    /// Train once and keep the reports paired with their source tree.
    /// On a river start, action EVs use the returned strategies and f64
    /// opponent reaches. Training, stop metrics and optional root values
    /// remain native. Restoring a snapshot retains its saved values.
    pub fn solve(self) -> Result<Solved, String> {
        let (estimate, mut solution) = crate::solve_with_estimate(self.spot.clone())?;
        self.check_actions(&solution)?;
        native::river_values(&self, &mut solution)?;
        Ok(Solved {
            tree: self,
            estimate,
            solution,
            method: Method::Native,
        })
    }

    fn check_actions(&self, solution: &Solution) -> Result<(), String> {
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
        Ok(())
    }
}

const TOO_WIDE: &str = "street exceeds 64 decisions, reduce bet sizes or the raise cap";

/// A completed solve with exactly one report per decision.
#[derive(Debug)]
pub struct Solved {
    tree: Tree,
    estimate: Estimate,
    solution: Solution,
    method: Method,
}

impl Solved {
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// Identifies the solver, including the actual storage used for compact runs.
    pub fn method(&self) -> &Method {
        &self.method
    }

    /// Native solves use the native preflight estimate. For compact solves,
    /// node counts describe the physical tree, memory is the logical budget
    /// in MiB, and seconds_per_iteration is measured through the completed
    /// checkpoint (including setup) at the requested thread limit.
    pub fn estimate(&self) -> &Estimate {
        &self.estimate
    }

    pub fn solution(&self) -> &Solution {
        &self.solution
    }

    /// Build a fresh subgame after a call or check-through, including the
    /// final action in `line`. Pass a native card ID (0..52). The ranges keep
    /// their unnormalized reach. Solving again can change the strategy.
    /// Starting-street locks and report requests end with the street.
    /// The new spot retains the applicable betting menus and solve limits.
    pub fn next_spot(&self, line: &[impl AsRef<str>], card: Card) -> Result<Spot, String> {
        let (last, prefix) = line.split_last().ok_or("select a call or check-through")?;
        let end = self.tree.decision(prefix)?;
        let choice = end.choice(last.as_ref())?;
        let (pot, stack) = match choice.next {
            Next::Deal { pot, stack } => (pot, stack),
            Next::Decision(_) => return Err("another decision is required before dealing".into()),
            Next::Fold => return Err("a fold ends the hand".into()),
            Next::Showdown => {
                return Err("no more betting after a showdown or called all-in".into());
            }
        };
        let mut spot = self.tree.spot.clone();
        let board = parse_board(&spot.board)?;
        if card >= 52 || board.contains(&card) {
            return Err("choose an unused card from the deck".into());
        }
        // The last two actions belong to different players. Each report's
        // reach already includes the input weight and earlier own actions.
        let (previous, path) = prefix.split_last().ok_or("missing prior action")?;
        let other = self.tree.decision(path)?;
        [spot.oop_range, spot.ip_range] = self.reached(
            [(end, choice), (other, other.choice(previous.as_ref())?)],
            card,
        )?;
        spot.board.push(' ');
        spot.board.push_str(&card_name(card));
        spot.pot = pot;
        spot.stack = stack;
        spot.lines.clear();
        spot.locks.clear();
        spot.flop = None;
        spot.flop_ip = None;
        let ip_aggressor = choice.action.kind == Kind::Call && end.player == 0;
        if board.len() == 3 {
            let turn = spot.turn.as_mut().ok_or("missing turn menu")?;
            start_menu(turn, &mut spot.turn_ip, ip_aggressor);
        } else {
            spot.turn = None;
            spot.turn_ip = None;
            start_menu(&mut spot.river, &mut spot.river_ip, ip_aggressor);
        }
        spot.validate()?;
        Ok(spot)
    }

    fn reached(
        &self,
        actions: [(&Decision, &Choice); 2],
        card: Card,
    ) -> Result<[String; 2], String> {
        let mut ranges = [Vec::new(), Vec::new()];
        for (node, choice) in actions {
            let report = &self.solution.nodes[node.index];
            for c in &report.combos {
                let weight = c.reach * c.strategy[choice.column];
                if weight == 0. {
                    continue;
                }
                let cards: [Card; 2] = parse_board(&c.cards)?
                    .try_into()
                    .map_err(|_| "expected two hole cards")?;
                if !cards.contains(&card) {
                    ranges[node.player].push(Combo { cards, weight });
                }
            }
        }
        let live = |p: usize| {
            ranges[p]
                .iter()
                .filter(|a| {
                    ranges[1 - p]
                        .iter()
                        .any(|b| !a.overlaps(b) && a.weight * b.weight > 0.)
                })
                .map(|c| {
                    let [a, b] = c.cards.map(card_name);
                    format!("{a}{b}:{}", c.weight)
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let oop = live(0);
        if oop.is_empty() {
            return Err("no compatible hands reach this line and card".into());
        }
        Ok([oop, live(1)])
    }
}

// A fresh root has no previous aggressor. Preserve the normal IP bets if
// the previous IP aggression selects a different OOP leading menu.
fn start_menu(oop: &mut Menu, ip: &mut Option<Menu>, ip_aggressor: bool) {
    if let Some(donk) = oop.donk.take()
        && ip_aggressor
    {
        ip.get_or_insert_with(|| oop.clone());
        oop.bet = donk;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_unblocked_call_after_a_raise() {
        let spot = crate::from_json(
            br#"{
            "board":"Kc Td 7h 4s 2c", "pot":10, "stack":30,
            "oop_range":"AsAd,3d3s:1e-20", "ip_range":"AsAh,QhQs",
            "river":{"bet":[50],"raise":[50],"allin":false}, "raise_cap":1,
            "target_exploitability":0, "max_iterations":1
        }"#,
        )
        .unwrap();
        let solved = Tree::new(spot).unwrap().solve().unwrap();
        let node = solved
            .tree()
            .decision(&["check", "bet:5", "raise:15"])
            .unwrap();
        let hands = &solved.solution().nodes[node.index].combos;
        let aces = hands.iter().find(|h| h.cards == "AsAh").unwrap();
        // Only 3d3s can hold this line against AsAh.
        assert_eq!(aces.ev[node.choice("call").unwrap().column], Some(25.));
    }

    #[test]
    fn only_exact_reached_lines_continue() {
        let spot = crate::from_json(
            br#"{
            "board":"Qs 9h 4d 2c", "pot":10, "stack":40,
            "oop_range":"AsAd:0.5,8d8h", "ip_range":"AhAc",
            "turn":{"bet":[50]}, "river":{"bet":[],"allin":false},
            "target_exploitability":1, "max_iterations":2,
            "locks":[
                {"line":[], "strategy":{"check":1}},
                {"line":["check"], "strategy":{"bet:5":0.75,"check":0.25}},
                {"line":["check","bet:5"], "strategy":{"call":0.5,"fold":0.5}}
            ]
        }"#,
        )
        .unwrap();
        let solved = Tree::new(spot).unwrap().solve().unwrap();
        let card = chop_solver::cards::parse_card("8d").unwrap();
        let river = solved.next_spot(&["check", "bet:5", "call"], card).unwrap();
        assert_eq!((river.pot, river.stack), (20., 35.));
        assert_eq!(river.oop_range, "AsAd:0.25");
        assert_eq!(river.ip_range, "AhAc:0.75");
        assert!(
            solved
                .next_spot(&["check", "bet:5.1", "call"], card)
                .is_err()
        );
        assert!(solved.next_spot(&["bet:5", "call"], card).is_err());
        assert!(solved.next_spot(&["allin", "call"], card).is_err());
    }
}
