use super::{CheckpointScope, Layout, Method, Mode, Plan, Schedule, Session, Spot};
use crate::{equity::symmetry::Street, navigation::snapshot, postflop::NodeKind};
use chop_solver::tree::{Kind, Street as Round};
use siphasher::sip::SipHasher13;
use std::hash::Hasher;

// Prefix variable length inputs. The standard Hash trait, enum discriminants
// and native word sizes are not stable parts of a checkpoint format.
fn indices(h: &mut SipHasher13, values: &[usize]) {
    for &index in values {
        h.write(&(index as u64).to_le_bytes());
    }
}

fn bytes(h: &mut SipHasher13, data: &[u8]) {
    indices(h, &[data.len()]);
    h.write(data);
}

fn samples(h: &mut SipHasher13, values: &[f32]) {
    indices(h, &[values.len()]);
    for &value in values {
        h.write(&value.to_le_bytes());
    }
}

// These fields can be replaced by weight normalization and line expansion.
pub(in super::super) fn source(spot: &Spot, method: Method) -> Option<u64> {
    if !spot.locks.is_empty()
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
    let mut h = SipHasher13::new();
    // Keep the original Stock identity. For every other method bind
    // the tagged update rule even when its layout is identical.
    if method != Method::Standard(Schedule::Stock) {
        h.write(&Session::checkpoint_version(method).to_le_bytes());
    }
    bytes(&mut h, spot.oop_range.as_bytes());
    bytes(&mut h, spot.ip_range.as_bytes());
    indices(&mut h, &[spot.lines.len()]);
    for line in &spot.lines {
        indices(&mut h, &[line.len()]);
        for action in line {
            bytes(&mut h, action.as_bytes());
        }
    }
    Some(h.finish())
}

pub(super) fn geometry(
    scope: CheckpointScope,
    source: u64,
    requested: Mode,
    layout: &Layout,
    plan: Option<&Plan>,
) -> Result<u64, String> {
    let tree = layout.tree();
    let mut h = SipHasher13::new();
    match scope {
        CheckpointScope::Build => bytes(&mut h, env!("CARGO_PKG_VERSION").as_bytes()),
        #[cfg(target_os = "macos")]
        CheckpointScope::Study => bytes(&mut h, b"WSolver Stock study"),
    }
    bytes(&mut h, std::env::consts::ARCH.as_bytes());
    bytes(&mut h, std::env::consts::OS.as_bytes());
    h.write(&source.to_le_bytes());
    let mode = match requested {
        Mode::Physical => 0,
        Mode::Suits => 1,
    };
    h.write(&[
        u8::from(cfg!(debug_assertions)),
        mode,
        u8::from(plan.is_some()),
    ]);
    bytes(&mut h, &snapshot::comparison_identity(tree.spot(), tree)?);
    indices(&mut h, &[layout.starting_nodes().len()]);
    indices(&mut h, layout.starting_nodes());
    for range in layout.ranges() {
        indices(&mut h, &[range.len()]);
        for hand in range {
            h.write(&hand.cards);
            h.write(&hand.weight.to_le_bytes());
        }
    }
    indices(&mut h, &[layout.nodes().len()]);
    for node in layout.nodes() {
        indices(&mut h, &[node.offset, node.cells]);
        match &node.kind {
            NodeKind::Decision {
                player,
                actions,
                own_cells,
            } => {
                h.write(b"D");
                indices(&mut h, &[*player, *own_cells, actions.len()]);
                for a in actions {
                    h.write(&[match a.action.kind {
                        Kind::Check => 0,
                        Kind::Bet => 1,
                        Kind::Call => 2,
                        Kind::Raise => 3,
                        Kind::AllIn => 4,
                        Kind::Fold => 5,
                    }]);
                    h.write(&a.action.amount.to_le_bytes());
                    indices(&mut h, &[a.child]);
                }
            }
            NodeKind::Chance {
                next,
                fanout,
                denominator,
                child,
                stride,
            } => {
                h.write(&[
                    b'C',
                    match next {
                        Round::Flop => 3,
                        Round::Turn => 4,
                        Round::River => 5,
                    },
                ]);
                indices(&mut h, &[*fanout, *denominator, *child, *stride]);
            }
            NodeKind::Fold { folder, total } => {
                h.write(b"F");
                indices(&mut h, &[*folder]);
                samples(&mut h, total);
            }
            NodeKind::Showdown { total } => {
                h.write(b"S");
                samples(&mut h, total);
            }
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

fn street(s: Street<'_>, h: &mut SipHasher13) {
    indices(h, &[s.orbits().len()]);
    for orbit in s.orbits() {
        bytes(h, orbit.members());
        for &card in orbit.members() {
            let map = s.get(card).unwrap().map;
            for seat in 0..2 {
                let rows = map.inverse_rows(seat);
                indices(h, &[rows.len()]);
                for row in rows {
                    h.write(&row.to_le_bytes());
                }
            }
        }
    }
}

pub(super) fn audit(session: &Session) -> u64 {
    let m = session.latest().unwrap();
    let p = m.progress;
    let mut h = SipHasher13::new();
    h.write(&p.iterations.to_le_bytes());
    h.write(&m.max_iterations.to_le_bytes());
    h.write(&m.target_exploitability.to_le_bytes());
    h.write(&[u8::from(session.trainer.paired)]);
    for pair in [p.ev, p.best_response_ev, p.gain] {
        h.write(pair.map(f64::to_le_bytes).as_flattened());
    }
    for value in [p.expected_rake, p.balance_residual, p.mean_gain_pct] {
        h.write(&value.to_le_bytes());
    }
    samples(&mut h, m.root_policy);
    indices(&mut h, &[m.nodes.len()]);
    for node in m.nodes {
        h.write(&node.opponent_reach.to_le_bytes());
        indices(&mut h, &[node.combos.len()]);
        for hand in &node.combos {
            bytes(&mut h, hand.cards.as_bytes());
            h.write(&hand.weight.to_le_bytes());
            h.write(&hand.reach.to_le_bytes());
            samples(&mut h, &hand.strategy);
            indices(&mut h, &[hand.ev.len()]);
            for ev in &hand.ev {
                h.write(&[u8::from(ev.is_some())]);
                if let Some(value) = ev {
                    h.write(&value.to_le_bytes());
                }
            }
        }
    }
    h.finish()
}
