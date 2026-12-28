//! Edit and train the exact public menus on the starting street.
//!
//! ```
//! use wsolver::navigation::Tree;
//! let tree = Tree::new(wsolver::from_json(wsolver::DEMO.as_bytes())?)?;
//! let bet = tree.removal(&[], 0, "bet:10")?;
//! let view = tree.restrict(&[bet])?;
//! assert_eq!(view.decisions()[0].choices.len(), 1); // check only
//! assert!(view.decision(&["bet:10"]).is_err());
//! assert!(view.decision(&["check"])?.choice("bet:10").is_ok());
//! # Ok::<(), String>(())
//! ```

mod solve;
pub use solve::RestrictedSolution;

use super::{Choice, Decision, Kind, MAX_DECISIONS, Next, Node, Tree};
use crate::postflop::{self, Layout, sharing};
use chop_solver::{cards::Card, range::Combo};

/// One exact legal action to remove for every hand. Both references
/// and their indices belong to the original, unrestricted tree.
#[derive(Clone, Copy, Debug)]
pub struct Removal<'a> {
    decision: &'a Decision,
    choice: &'a Choice,
}

impl<'a> Removal<'a> {
    pub fn decision(&self) -> &'a Decision {
        self.decision
    }

    pub fn choice(&self) -> &'a Choice {
        self.choice
    }
}

/// A read-only projection. The original Spot still describes the full
/// game. No Tree or Layout escapes this view: existing solvers and
/// snapshot readers would rebuild that full game from the Spot.
#[derive(Debug)]
pub struct Restricted<'a> {
    layout: Layout,
    projection: Projection<'a>,
    removed: Vec<Removal<'a>>,
}

// Bind the cut indices to the original input across weight preparation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Projection<'a> {
    source: &'a crate::Spot,
    cuts: Cuts,
}

impl<'a> Projection<'a> {
    pub(crate) fn input(self) -> (&'a crate::Spot, Cuts) {
        (self.source, self.cuts)
    }
}

// Only Tree::restrict can construct a nonempty set. Slots identify the
// original reply decisions, never a percentage or a projected column.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cuts([bool; MAX_DECISIONS]);

impl Cuts {
    pub(crate) const NONE: Self = Self([false; MAX_DECISIONS]);
}

impl Tree {
    /// Select a bet, raise-to or explicit `allin` key from the actual
    /// menu after merging and stack clipping. OOP is 0, IP is 1.
    pub fn removal(&self, line: &[&str], player: usize, key: &str) -> Result<Removal<'_>, String> {
        let decision = self.decision(line)?;
        if decision.player != player {
            return Err("wrong player for this decision".into());
        }
        let choice = decision.choice(key)?;
        if !matches!(choice.action.kind, Kind::Bet | Kind::Raise | Kind::AllIn) {
            return Err("check, fold and call must stay available".into());
        }
        Ok(Removal { decision, choice })
    }

    /// Compile a Compact f32 template without solving. The unrestricted
    /// tree must fit the ordinary decision and builder caps. An empty list
    /// keeps the original layout. Only the original tree supports snapshots.
    /// Reject locks with edits, foreign trees (including clones), duplicates
    /// and any edit below a removed action, regardless of input order.
    pub fn restrict<'a>(&'a self, edits: &[Removal<'a>]) -> Result<Restricted<'a>, String> {
        // Each aggressive action leads to a distinct reply decision.
        if edits.len() >= self.decisions.len() {
            return Err("too many removals for this tree".into());
        }
        if !edits.is_empty() && !self.spot.locks.is_empty() {
            return Err("cannot restrict a locked tree".into());
        }
        let mut cut = [false; MAX_DECISIONS];
        for edit in edits {
            let d = edit.decision;
            if !self
                .decisions
                .get(d.index)
                .is_some_and(|own| std::ptr::eq(own, d))
            {
                return Err("removal belongs to another tree".into());
            }
            let Next::Decision(child) = edit.choice.next else {
                return Err("expected a reply to an aggressive action".into());
            };
            if std::mem::replace(&mut cut[child], true) {
                return Err("duplicate removal".into());
            }
        }
        let projection = Projection {
            source: &self.spot,
            cuts: Cuts(cut),
        };
        let layout = Layout::project(self, projection.cuts)?;
        let mut removed = edits.to_vec();
        removed.sort_unstable_by_key(|r| (r.decision.index, r.choice.column));
        Ok(Restricted {
            layout,
            projection,
            removed,
        })
    }

    // Trim only the temporary builder's action/child pairs. Navigation and
    // cell accounting then visit the very same template. Native strategy
    // buffers are unused and discarded along with the builder.
    pub(crate) fn project(&mut self, root: &mut Node, Cuts(mut cut): Cuts) -> Result<(), String> {
        if !cut.contains(&true) {
            return Ok(());
        }
        self.trim(0, root, &mut cut)?;
        if cut.contains(&true) {
            return Err("removal lies below another removed action".into());
        }
        self.decisions.clear();
        self.visit(root, Vec::new(), false)?;
        self.spot.lines = self.decisions.iter().map(|d| d.line.clone()).collect();
        Ok(())
    }

    fn trim(
        &self,
        index: usize,
        node: &mut Node,
        cut: &mut [bool; MAX_DECISIONS],
    ) -> Result<(), String> {
        let Node::Decision {
            player,
            actions,
            children,
            ..
        } = node
        else {
            return Err("expected a starting-street decision".into());
        };
        let d = &self.decisions[index];
        if d.player != *player as usize
            || children.len() != actions.len()
            || !actions.iter().eq(d.choices.iter().map(|c| &c.action))
        {
            return Err("layout differs from the source decision".into());
        }
        for c in d.choices.iter().rev() {
            if let Next::Decision(child) = c.next {
                if std::mem::take(&mut cut[child]) {
                    actions.remove(c.column);
                    children.remove(c.column);
                } else {
                    self.trim(child, &mut children[c.column], cut)?;
                }
            }
        }
        Ok(())
    }
}

impl<'a> Restricted<'a> {
    // A comparison can shorten one operation's clock without rebinding edits
    // to a different tree. No result can borrow the temporary spot.
    pub(crate) fn with_time_limit<T>(
        self,
        seconds: f64,
        run: impl FnOnce(Restricted<'_>) -> T,
    ) -> T {
        let mut spot = self.projection.source.clone();
        spot.max_seconds = Some(seconds.min(spot.max_seconds.unwrap_or(60.)));
        run(Restricted {
            projection: Projection {
                source: &spot,
                ..self.projection
            },
            ..self
        })
    }

    /// Explicit cuts in original decision and column order.
    pub fn removed(&self) -> &[Removal<'a>] {
        &self.removed
    }

    /// Surviving decisions and choices with dense, projected indices.
    pub fn decisions(&self) -> &[Decision] {
        self.layout.tree().decisions()
    }

    pub fn decision(&self, line: &[&str]) -> Result<&Decision, String> {
        self.layout.tree().decision(line)
    }

    pub fn board(&self) -> &[Card] {
        self.layout.board()
    }

    pub fn ranges(&self) -> [&[Combo]; 2] {
        self.layout.ranges()
    }

    /// Preorder as in [Layout::nodes], including later streets.
    pub fn nodes(&self) -> &[postflop::Node] {
        self.layout.nodes()
    }

    /// Projected decision index to template node index.
    pub fn starting_nodes(&self) -> &[usize] {
        self.layout.starting_nodes()
    }

    /// Physical layout and two learned arrays only, excluding solver workspace.
    pub fn estimate(&self) -> postflop::Estimate {
        self.layout.estimate()
    }

    /// Use this view's node IDs with the resulting chance index.
    /// Unedited locked trees use physical storage as in Compact training.
    pub fn sharing(&self, mode: sharing::Mode) -> Result<sharing::Plan, &'static str> {
        let mode = if self.layout.tree().spot().locks.is_empty() {
            mode
        } else {
            sharing::Mode::Physical
        };
        sharing::Plan::new(&self.layout, mode)
    }
}

#[test]
fn removals_require_the_original_tree_and_a_surviving_line() -> Result<(), String> {
    let mut spot: crate::Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.raise_cap = 1;
    spot.river.raise_chips.push(20.);
    spot.allin_threshold = 1.;
    let tree = Tree::new(spot)?;
    let bet = tree.removal(&[], 0, "bet:10")?;
    let raise = tree.removal(&["bet:10"], 1, "raise:20")?;
    assert!(tree.clone().restrict(&[bet]).is_err());
    assert!(tree.restrict(&[raise, bet]).is_err());

    let view = tree.restrict(&[raise])?;
    let reply = view.decision(&["bet:10"])?;
    assert_eq!(reply.choices.len(), 2);
    assert_eq!(reply.choice("fold")?.column, 0);
    assert_eq!(reply.choice("call")?.column, 1);
    Ok(())
}
