use super::{Branch, Estimate, Node, NodeKind, Street, locks::Fixed};
use crate::{
    Spot,
    navigation::{MAX_DECISIONS, Tree, restrict::Cuts},
};
use chop_solver::{
    cards::{Card, parse_board},
    cells::Storage,
    range::{Combo, parse_range},
    tree::{Builder, Deal, NO_CARD, Node as Native},
};

// The allocating builder stops expanding decisions at its budget. Its
// counting mode would enumerate the whole tree even after exceeding it.
const MAX_BUILD_MB: usize = 4;
const TOO_LARGE: &str = "postflop layout is too large, reduce bet sizes or the raise cap";

#[derive(Debug)]
pub struct Layout {
    tree: Tree,
    board: Vec<Card>,
    ranges: [Box<[Combo]>; 2],
    nodes: Box<[Node]>,
    starting: Box<[usize]>,
    pub(super) locks: Box<[Fixed]>,
    estimate: Estimate,
}

impl Layout {
    /// Compile a street start in f32, including starting-street locks. The temporary
    /// native tree uses one combo per player and at most 4 MiB of builder budget.
    /// Check [Estimate::fits] before considering any strategy allocation.
    pub fn new(spot: Spot) -> Result<Self, String> {
        Self::with_cuts(spot, Cuts::NONE)
    }

    pub(super) fn with_cuts(spot: Spot, cuts: Cuts) -> Result<Self, String> {
        Self::check_input(&spot)?;
        Self::compile(Tree::new(spot)?, cuts)
    }

    pub(crate) fn into_tree(self) -> Tree {
        self.tree
    }

    pub(crate) fn project(tree: &Tree, cut: Cuts) -> Result<Self, String> {
        Self::check_input(tree.spot())?;
        Self::compile(tree.clone(), cut)
    }

    fn check_input(spot: &Spot) -> Result<(), String> {
        if spot.storage != Storage::F32 {
            return Err("postflop layout requires f32 storage".into());
        }
        if !(1..=64).contains(&spot.threads) || spot.max_seconds.is_some_and(|t| t > 3600.) {
            return Err("expected 1 to 64 threads and at most 3600 seconds".into());
        }
        // Direct Rust callers can bypass the JSON size limit. Bound the
        // text passed to native parsers and off-tree error formatting too.
        if [&spot.board, &spot.oop_range, &spot.ip_range]
            .into_iter()
            .chain(spot.lines.iter().take(MAX_DECISIONS).flatten())
            .chain(
                spot.locks
                    .iter()
                    .flat_map(|l| l.line.iter().chain(l.hands.iter()).chain(l.strategy.keys())),
            )
            .try_fold(crate::MAX_INPUT_BYTES, |left, s| {
                left.checked_sub(s.len() + 1)
            })
            .is_none()
        {
            return Err("board, ranges, report lines and locks exceed 1 MiB".into());
        }
        Ok(())
    }

    fn compile(mut tree: Tree, cut: Cuts) -> Result<Self, String> {
        let spot = tree.spot();
        let board = parse_board(&spot.board)?;
        let ranges = [
            parse_range(&spot.oop_range, &board)?,
            parse_range(&spot.ip_range, &board)?,
        ];
        let street = Street::of(board.len()).ok_or("expected a flop, turn or river")?;

        // Betting depends on prior actions, never on which card fell. One
        // legal public runout lets the native builder carry aggression,
        // remaining stacks and all-in transitions through every street.
        let mut deals = vec![Vec::new(); NO_CARD + 1];
        let mut slot = NO_CARD;
        for card in (0..52).filter(|c| !board.contains(c)).take(5 - board.len()) {
            deals[slot].push(Deal {
                card,
                mirrors: vec![],
            });
            slot = card as usize;
        }
        let mut spec = spot.clone();
        spec.max_memory_mb = spec.max_memory_mb.min(MAX_BUILD_MB);
        let mut builder = Builder::new(&spec, street, [1, 1], &deals);
        let mut root = builder.build();
        // The native budget check runs at decisions, before the last leaves.
        if builder.over_budget || builder.node_bytes + builder.bytes > spec.max_memory_mb << 20 {
            return Err(TOO_LARGE.into());
        }

        tree.project(&mut root, cut)?;

        let mut out = Compiler {
            widths: ranges.each_ref().map(Vec::len),
            nodes: Vec::with_capacity(builder.nodes),
            starting: Vec::with_capacity(tree.decisions().len()),
            physical: 0,
            branches: 0,
        };
        let cells = out.visit(&root, board.len(), 0, 1)?;
        let locks = Fixed::compile(&tree, &out.starting, &board, &ranges)?;
        let template_bytes = locks.iter().map(Fixed::bytes).sum::<usize>()
            + out.nodes.len() * size_of::<Node>()
            + out.branches * size_of::<Branch>()
            + out.starting.len() * size_of::<usize>();
        let payload_bytes = cells.checked_mul(2 * size_of::<f32>()).ok_or(TOO_LARGE)?;
        let estimate = Estimate {
            physical_nodes: out.physical,
            template_bytes,
            cells,
            payload_bytes,
            fits: payload_bytes.saturating_add(template_bytes) <= tree.spot().max_memory_mb << 20,
        };
        Ok(Self {
            tree,
            board,
            ranges: ranges.map(Vec::into_boxed_slice),
            nodes: out.nodes.into_boxed_slice(),
            starting: out.starting.into_boxed_slice(),
            locks,
            estimate,
        })
    }

    /// Canonical starting-street decisions and exact action keys.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    pub fn board(&self) -> &[Card] {
        &self.board
    }

    /// Starting-board combos in native row order, OOP then IP.
    pub fn ranges(&self) -> [&[Combo]; 2] {
        self.ranges.each_ref().map(AsRef::as_ref)
    }

    /// Preorder, root at zero. At a decision split off its own cells, then
    /// take each action child's cell count in order. At chance the children
    /// are equal consecutive slices. Still visit them when the stride is zero.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Maps each [Tree::decisions] index to the corresponding template node.
    pub fn starting_nodes(&self) -> &[usize] {
        &self.starting
    }

    pub fn estimate(&self) -> Estimate {
        self.estimate
    }
}

struct Compiler {
    widths: [usize; 2],
    nodes: Vec<Node>,
    starting: Vec<usize>,
    physical: usize,
    branches: usize,
}

impl Compiler {
    // Emit once in preorder. Count physical nodes top down by multiplicity,
    // and cells bottom up so a chance stride includes all later cards.
    fn visit(
        &mut self,
        native: &Native,
        board_len: usize,
        offset: usize,
        copies: usize,
    ) -> Result<usize, String> {
        self.physical = self.physical.checked_add(copies).ok_or(TOO_LARGE)?;
        let index = self.nodes.len();
        // Reserve the parent slot until the child spans are known.
        self.nodes.push(Node {
            offset,
            cells: 0,
            kind: NodeKind::Showdown { total: [0.; 2] },
        });
        let mut cells = 0;
        let kind = match native {
            Native::Decision {
                player,
                actions,
                children,
                ..
            } => {
                let player = *player as usize;
                if copies == 1 {
                    self.starting.push(index);
                }
                // Native menus and a 52-card deck bound this local product.
                let own_cells = if actions.len() == 1 {
                    0
                } else {
                    self.widths[player] * actions.len()
                };
                cells = own_cells;
                let mut branches = Vec::with_capacity(actions.len());
                for (&action, child) in actions.iter().zip(children) {
                    branches.push(Branch {
                        action,
                        child: self.nodes.len(),
                    });
                    let start = offset.checked_add(cells).ok_or(TOO_LARGE)?;
                    let count = self.visit(child, board_len, start, copies)?;
                    cells = cells.checked_add(count).ok_or(TOO_LARGE)?;
                }
                self.branches += branches.len();
                NodeKind::Decision {
                    player,
                    actions: branches.into_boxed_slice(),
                    own_cells,
                }
            }
            Native::Chance {
                children, cards, ..
            } => {
                let [only] = children.as_slice() else {
                    return Err("expected a single runout template".into());
                };
                let child = self.nodes.len();
                let fanout = 52 - board_len;
                let count = copies.checked_mul(fanout).ok_or(TOO_LARGE)?;
                let stride = self.visit(only, board_len + 1, offset, count)?;
                cells = fanout.checked_mul(stride).ok_or(TOO_LARGE)?;
                NodeKind::Chance {
                    next: Street::of(board_len + 1).ok_or("cannot deal past the river")?,
                    fanout,
                    denominator: *cards as usize,
                    child,
                    stride,
                }
            }
            Native::Fold { folder, total, .. } => NodeKind::Fold {
                folder: *folder,
                total: *total,
            },
            Native::Showdown { total, .. } => NodeKind::Showdown { total: *total },
        };
        self.nodes[index] = Node {
            offset,
            cells,
            kind,
        };
        Ok(cells)
    }
}

#[test]
fn forced_checks_keep_later_cells_but_a_called_shove_only_runs_out() {
    let mut spot: Spot = crate::from_json(include_bytes!("../../examples/flop.json")).unwrap();
    spot.river.bet.push(50.);
    let layout = Layout::new(spot).unwrap();
    let nodes = layout.nodes();
    let NodeKind::Decision {
        actions, own_cells, ..
    } = &nodes[0].kind
    else {
        panic!()
    };
    // Two hands check or shove. A check forces checks until the river.
    // Each river has two actions for each player both opening and facing a bet.
    let river = 2 * (2 + 1 + 1 + 2);
    let after_check = &nodes[actions[0].child];
    assert_eq!((*own_cells, after_check.offset), (4, 4));
    assert_eq!(after_check.cells, 49 * 48 * river);
    let facing = &nodes[actions[1].child];
    assert_eq!(facing.offset, 4 + after_check.cells);
    assert_eq!(facing.cells, 2); // One IP hand folds or calls.
    assert_eq!(layout.estimate().cells, facing.offset + facing.cells);
}
