use super::{Layout, Method, Mode, Plan, Schedule, Session, Spot};
use crate::{equity::symmetry::Street, navigation::snapshot, postflop::NodeKind};
use std::hash::{DefaultHasher, Hash, Hasher};

// These fields can be replaced by weight normalization and line expansion.
pub(in super::super) fn source(spot: &Spot, method: Method) -> Option<u64> {
    if !matches!(method, Method::Standard(Schedule::Stock))
        || !spot.locks.is_empty()
        || spot.root_values
        || !spot.after.is_empty()
        || spot.oop_range.len() + spot.ip_range.len() > crate::MAX_INPUT_BYTES
        || spot.lines.len() > crate::navigation::MAX_DECISIONS
    {
        return None;
    }
    // Bound work before the trainer validates direct Rust inputs.
    spot.lines
        .iter()
        .flatten()
        .try_fold(crate::MAX_INPUT_BYTES, |left, s| {
            left.checked_sub(s.len() + 1)
        })?;
    let mut h = DefaultHasher::new();
    (&spot.oop_range, &spot.ip_range, &spot.lines).hash(&mut h);
    Some(h.finish())
}

pub(super) fn geometry(
    source: u64,
    requested: Mode,
    layout: &Layout,
    plan: Option<&Plan>,
) -> Result<u64, String> {
    let tree = layout.tree();
    let mut h = DefaultHasher::new();
    (
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        std::env::consts::OS,
        cfg!(debug_assertions),
        source,
        requested as u8,
        plan.is_some(),
    )
        .hash(&mut h);
    snapshot::comparison_identity(tree.spot(), tree)?.hash(&mut h);
    layout.starting_nodes().hash(&mut h);
    for range in layout.ranges() {
        range.len().hash(&mut h);
        for hand in range {
            (hand.cards, hand.weight.to_bits()).hash(&mut h);
        }
    }
    for node in layout.nodes() {
        (node.offset, node.cells, std::mem::discriminant(&node.kind)).hash(&mut h);
        match &node.kind {
            NodeKind::Decision {
                player,
                actions,
                own_cells,
            } => {
                (player, own_cells, actions.len()).hash(&mut h);
                for a in actions {
                    (a.action.kind as u8, a.action.amount.to_bits(), a.child).hash(&mut h);
                }
            }
            NodeKind::Chance {
                next,
                fanout,
                denominator,
                child,
                stride,
            } => {
                (*next as u8, fanout, denominator, child, stride).hash(&mut h);
            }
            NodeKind::Fold { folder, total } => (folder, total.map(f32::to_bits)).hash(&mut h),
            NodeKind::Showdown { total } => total.map(f32::to_bits).hash(&mut h),
        }
    }
    if let Some(suits) = plan.and_then(Plan::symmetry) {
        street(suits.root(), &mut h);
        if layout.board().len() == 3 {
            for orbit in suits.root().orbits() {
                street(
                    suits
                        .after_turn(orbit.representative())
                        .ok_or("missing suit map")?,
                    &mut h,
                );
            }
        }
    }
    Ok(h.finish())
}

fn street(s: Street<'_>, h: &mut DefaultHasher) {
    for orbit in s.orbits() {
        orbit.members().hash(h);
        for &card in orbit.members() {
            let map = s.get(card).unwrap().map;
            for seat in 0..2 {
                map.inverse_rows(seat).hash(h);
            }
        }
    }
}

pub(super) fn audit(session: &Session) -> u64 {
    let m = session.latest().unwrap();
    let p = m.progress;
    let mut h = DefaultHasher::new();
    (
        p.iterations,
        m.max_iterations,
        m.target_exploitability.to_bits(),
        session.trainer.paired,
    )
        .hash(&mut h);
    p.ev.map(f64::to_bits).hash(&mut h);
    p.best_response_ev.map(f64::to_bits).hash(&mut h);
    p.gain.map(f64::to_bits).hash(&mut h);
    [p.expected_rake, p.balance_residual, p.mean_gain_pct]
        .map(f64::to_bits)
        .hash(&mut h);
    for value in m.root_policy {
        value.to_bits().hash(&mut h);
    }
    for node in m.nodes {
        node.opponent_reach.to_bits().hash(&mut h);
        for hand in &node.combos {
            (hand.weight.to_bits(), hand.reach.to_bits()).hash(&mut h);
            for p in &hand.strategy {
                p.to_bits().hash(&mut h);
            }
            for ev in &hand.ev {
                ev.map(f32::to_bits).hash(&mut h);
            }
        }
    }
    h.finish()
}
