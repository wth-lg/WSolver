//! Heads-up postflop betting templates for full physical runouts.
//!
//! [Layout] compiles a spot without training or allocating a strategy.
//! The input's suit-isomorphism setting is preserved for [crate::navigation]
//! but never merges cards or strategy rows in this layout.

pub mod frequency;
mod layout;
mod locks;
pub mod sharing;
mod train;
pub mod update;
pub use crate::river::RakedProgress;
pub use chop_solver::tree::{Action, Street};
pub use layout::Layout;
pub use train::{
    ChanceWork, CompactEstimate, Continuation, ContinuationAction, ContinuationValues,
    FrequencyReport, Measurement, Outcome, Preflight, Progress, ReportedOutcome, Selection,
    Session, SessionStop, Trainer, Trial, WideStockPlan, inspect, prizes,
};

// Only the private Mac study store opts into compatible releases. Standalone
// checkpoints retain the package key and the local single slot checks dyld.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckpointScope {
    Build,
    #[cfg(target_os = "macos")]
    Study,
}

/// An action in native column order and its child in [Layout::nodes].
#[derive(Debug, Clone, Copy)]
pub struct Branch {
    /// The amount is the player's total commitment on this street.
    pub action: Action,
    pub child: usize,
}

/// A node represents one betting line across every runout that reaches it.
#[derive(Debug)]
pub struct Node {
    /// First cell in either array when all enclosing card ordinals are zero.
    /// For each enclosing chance add the card's zero-based ordinal times its stride.
    pub offset: usize,
    /// Includes this node and all descendants, expanding every later card.
    pub cells: usize,
    pub kind: NodeKind,
}

#[derive(Debug)]
pub enum NodeKind {
    Decision {
        /// OOP = 0, IP = 1.
        player: usize,
        actions: Box<[Branch]>,
        /// Prefix of the subtree in each array. Zero for a forced action.
        /// Otherwise index by column × starting range length + combo.
        own_cells: usize,
    },
    Chance {
        next: Street,
        /// Visit every card outside the current public board in ascending card order.
        fanout: usize,
        /// Divide the sum for a fixed private deal by this many legal cards.
        /// Mask blocked hands without renumbering the public branches.
        denominator: usize,
        child: usize,
        /// Cells in one child's full subtree. Can be zero, e.g. after an all-in.
        stride: usize,
    },
    /// Both totals count chips committed since the start of the spot.
    Fold { folder: usize, total: [f32; 2] },
    /// Both totals count chips committed since the start of the spot.
    Showdown { total: [f32; 2] },
}

/// Logical storage only. Excludes the input, navigation tree, ranges, temporary
/// builder, allocator overhead and any future solver workspace.
#[derive(Debug, Clone, Copy)]
pub struct Estimate {
    /// Count each occurrence on each physical runout, including terminals.
    pub physical_nodes: usize,
    /// Stored nodes, action branches, starting-decision index and fixed policies.
    pub template_bytes: usize,
    /// Number of f32 elements in EACH of the regret and average arrays.
    pub cells: usize,
    /// Combined byte count of both arrays.
    pub payload_bytes: usize,
    /// Whether the template and these two arrays alone fit max_memory_mb.
    pub fits: bool,
}
