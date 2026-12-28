use super::{CLASSES, matchups};
use crate::table::{Node, Tree, train::Seat};
use chop_solver::equity::BOARDS;
use rayon::{ThreadPool, prelude::*};
use std::sync::atomic::{AtomicBool, Ordering};

/// Pass this budget to [Tree::new]. It includes the root and terminal nodes.
/// Each evaluation uses at most `2 * MAX_NODES * CLASSES²` matchup visits
/// and a policy contains exactly `(node_count - 1) * CLASSES` probabilities.
pub const MAX_NODES: usize = 256;

/// Net ticks from before posting. A seat's gain is the improvement from
/// optimizing its entire policy against the other seat's frozen strategy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Evaluation {
    pub seats: [Seat; 2],
    /// Half NashConv in ticks.
    pub mean_gain: f64,
}

/// A validated, immutable strategy for both seats on one particular [Tree].
/// Construct with [Prepared::policy].
pub struct Policy<'a> {
    tree: &'a Tree,
    probabilities: Vec<f64>,
}

impl Policy<'_> {
    /// Probabilities in [Node::choices] order for one acting [class](super::class_index).
    /// Returns `None` for a terminal, another tree or an invalid class.
    pub fn row(&self, node: Node<'_>, class: usize) -> Option<&[f64]> {
        if !std::ptr::eq(self.tree, node.tree) || class >= CLASSES {
            return None;
        }
        Branch::new(node)?.rows(self).nth(class)
    }
}

/// Full uniform private ranges, two seats, no ante or rake. All boards run
/// out without further betting. Each seat observes its own class and the
/// public action history. The caller owns the tree and the Rayon pool.
/// Reuse this workspace across policies. It stores two shared matchup
/// matrices and six class vectors per node.
pub struct Prepared<'a> {
    tree: &'a Tree,
    pool: &'a ThreadPool,
    branches: Vec<Branch>,
    frames: Vec<Frame>,
    chance: Chance,
}

type Vector = [f64; CLASSES];

struct Chance {
    pairs: Vec<Vector>,
    margin: Vec<Vector>,
    deals: f64,
}

struct Branch {
    node: usize,
    actor: usize,
    first: usize,
    width: usize,
}

impl Branch {
    fn new(node: Node<'_>) -> Option<Self> {
        let actor = node.actor()?;
        let mut choices = node.choices();
        Some(Self {
            node: node.index(),
            actor,
            width: choices.len(),
            first: choices.next().expect("decision has a child").1.index(),
        })
    }

    fn cells(&self) -> std::ops::Range<usize> {
        // Tree appends contiguous children in decision order. The root is
        // the only node without an incoming action.
        let start = (self.first - 1) * CLASSES;
        start..start + self.width * CLASSES
    }

    fn rows<'a>(&self, policy: &'a Policy<'_>) -> std::slice::ChunksExact<'a, f64> {
        policy.probabilities[self.cells()].chunks_exact(self.width)
    }
}

#[derive(Clone, Copy)]
enum Payoff {
    Fold(f64),     // net for seat zero
    Showdown(f64), // matched stake per board
}

impl Payoff {
    fn new(node: Node<'_>) -> Result<Self, &'static str> {
        let tie = node.settle(&[0, 0])?.net[0];
        if node.live_mask().count_ones() == 1 {
            return Ok(Self::Fold(tie as f64));
        }
        // Settlement returns any excess first. A tie then breaks even,
        // and swapping the winner changes only the sign of the net.
        let stake = node.settle(&[1, 0])?.net[0];
        if tie != 0 || node.settle(&[0, 1])?.net[0] != -stake {
            return Err("expected a symmetric heads-up showdown");
        }
        Ok(Self::Showdown(stake as f64 / f64::from(BOARDS)))
    }
}

struct Frame {
    terminal: Option<Payoff>,
    // For each seat, the probability of its own actions given its class.
    reach: [Vector; 2],
    // Include chance and the opponent's reach, even on unplayed hero lines.
    ev: [Vector; 2],
    best: [Vector; 2],
}

fn storage<T>(len: usize) -> Result<Vec<T>, &'static str> {
    let mut v = Vec::new();
    v.try_reserve_exact(len)
        .map_err(|_| "could not allocate heads-up evaluation storage")?;
    Ok(v)
}

impl<'a> Prepared<'a> {
    /// Check the node bound before reserving scratch or expanding the shared
    /// equity table. Cancellation returns `Ok(None)`. First-use expansion in
    /// [matchups] runs to completion before cancellation is checked again.
    pub fn new(
        tree: &'a Tree,
        pool: &'a ThreadPool,
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, &'static str> {
        if tree.seats != 2 || tree.ante != 0 {
            return Err("expected two seats and no ante");
        }
        let n = tree.node_count();
        if n > MAX_NODES {
            return Err("heads-up evaluation supports at most 256 nodes");
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut branches = storage(n)?;
        let mut frames = storage(n)?;
        for i in 0..n {
            let node = tree.node(i).unwrap();
            let terminal = if let Some(branch) = Branch::new(node) {
                branches.push(branch);
                None
            } else {
                Some(Payoff::new(node)?)
            };
            frames.push(Frame {
                terminal,
                reach: [[1.; CLASSES]; 2],
                ev: [[0.; CLASSES]; 2],
                best: [[0.; CLASSES]; 2],
            });
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut chance = Chance {
            pairs: storage(CLASSES)?,
            margin: storage(CLASSES)?,
            deals: 0.,
        };
        for row in matchups(pool).iter() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let pairs = row.against.map(|m| f64::from(m.pairs));
            chance.deals += pairs.iter().sum::<f64>();
            chance.pairs.push(pairs);
            chance
                .margin
                .push(row.against.map(|m| f64::from(m.wins) - f64::from(m.losses)));
        }
        Ok(Some(Self {
            tree,
            pool,
            branches,
            frames,
            chance,
        }))
    }

    /// Supply one flat matrix per decision, in increasing node index order.
    /// Rows follow [class_index](super::class_index) and columns follow the
    /// actor's [Node::choices]. Include all [CLASSES] rows even at unreachable
    /// histories. Values must be in `[0, 1]`. Row sums
    /// within 1e-12 of unity are normalized to remove rounding error.
    pub fn policy<P: AsRef<[f64]>>(
        &self,
        mut at: impl FnMut(Node<'a>) -> P,
    ) -> Result<Policy<'a>, &'static str> {
        // Every edge has exactly one parent and corresponds to one action.
        let mut probabilities = storage((self.tree.node_count() - 1) * CLASSES)?;
        for b in &self.branches {
            let matrix = at(self.tree.node(b.node).unwrap());
            let matrix = matrix.as_ref();
            if matrix.len() != CLASSES * b.width {
                return Err("expected one probability per class and legal action");
            }
            for row in matrix.chunks_exact(b.width) {
                let sum = row.iter().sum::<f64>();
                if row.iter().any(|p| !(0.0..=1.).contains(p)) || (sum - 1.).abs() > 1e-12 {
                    return Err("probabilities must be in [0, 1] and each row must sum to one");
                }
                probabilities.extend(row.iter().map(|p| p / sum));
            }
        }
        Ok(Policy {
            tree: self.tree,
            probabilities,
        })
    }

    /// Measure a frozen [Policy] created for this same tree instance. Cancellation returns
    /// `Ok(None)` and leaves the evaluator reusable. No training takes place.
    pub fn evaluate(
        &mut self,
        policy: &Policy<'_>,
        cancel: &AtomicBool,
    ) -> Result<Option<Evaluation>, &'static str> {
        self.check_policy(policy)?;
        Ok(self.measure(policy, cancel))
    }

    fn check_policy(&self, policy: &Policy<'_>) -> Result<(), &'static str> {
        if !std::ptr::eq(self.tree, policy.tree) {
            return Err("policy belongs to a different tree");
        }
        Ok(())
    }
}

mod chart;
mod flop;
mod train;
mod walk;

pub use chart::{ActionValue, Chart, Reach, ReachedClass};
pub use flop::{Flop, FlopRange};
pub use train::{Options, Report};

#[test]
fn response_can_shove_even_when_the_button_always_folds() {
    use crate::table::{Game, Menu};
    let game = Game {
        stacks: vec![16; 2],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        allow_limps: false,
        raises: vec![Menu {
            to: vec![],
            all_in: true,
        }],
    };
    let tree = Tree::new(&game, MAX_NODES).unwrap();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    let cancel = AtomicBool::new(false);
    let mut game = Prepared::new(&tree, &pool, &cancel).unwrap().unwrap();
    let folds = game.policy(|_| [1., 0.].repeat(CLASSES)).unwrap();
    let result = game.evaluate(&folds, &cancel).unwrap().unwrap();
    assert_eq!(result.seats.map(|s| s.ev), [-1., 1.]);
    assert_eq!(result.seats.map(|s| s.best_response_ev), [2., 1.]);
    assert_eq!(result.seats.map(|s| s.gain), [3., 0.]);
    assert_eq!(result.mean_gain, 1.5);
}
