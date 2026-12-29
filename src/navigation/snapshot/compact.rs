//! Compact reports carry the requested model and the last complete measurement.
//! They omit all learned arrays and cannot resume training.

use super::{
    ComboReport, Method, NodeReport, Reader, Solution, Solved, Stop, Tree, metrics, validate_row,
};
use crate::{
    equity::{runouts::Runouts, sweep::Board},
    navigation::CompactInfo,
    postflop::{
        Layout, NodeKind, Progress, Trainer,
        sharing::{Mode, Plan},
        update::{Method as TrainingMethod, Predictive, Schedule},
    },
};

const FORMAT: u16 = 2;
// Bump on changes to discounting, reach units, measurement or storage semantics.
const MODEL: u16 = 1;

// Stable wire IDs. Existing schedules keep their original tags.
fn key(schedule: TrainingMethod, requested: Mode) -> [u8; 2] {
    let rule = match schedule {
        TrainingMethod::Standard(Schedule::Stock) => 0,
        TrainingMethod::Standard(Schedule::CfrPlus) => 1,
        TrainingMethod::Standard(Schedule::DcfrPlus) => 2,
        TrainingMethod::Standard(Schedule::Dcfr) => 3,
        TrainingMethod::Standard(Schedule::Hs15) => 15,
        TrainingMethod::Standard(Schedule::Hs30) => 30,
        TrainingMethod::Predictive(Predictive::PcfrPlus) => 4,
        TrainingMethod::Predictive(Predictive::PdcfrPlus) => 5,
        TrainingMethod::Predictive(Predictive::Half) => 6,
    };
    [rule, u8::from(requested == Mode::Suits)]
}

impl Solved {
    /// Save the opening-street compact reports, including provisional results.
    /// Keep the spot, schedule and requested sharing for [Tree::restore_compact].
    /// Like [Self::snapshot], this is a bounded local format for trusted data.
    pub fn compact_snapshot(&self) -> Result<Vec<u8>, String> {
        self.require_free_frequency()?;
        let Method::Compact(info) = self.method() else {
            return Err("Use snapshot() for native solutions.".into());
        };
        let mut bytes = self.header(FORMAT, MODEL)?;
        let tree = self.tree();
        tree.check_actions(self.solution())?;
        tree.check_compact_rows(self.solution(), &false.into())?;
        let plan = Projection::new(tree, info.schedule, info.requested, info.estimated_bytes)?;
        if (plan.storage, plan.payload, plan.physical)
            != (
                info.storage,
                info.payload_bytes,
                info.physical_payload_bytes,
            )
        {
            return Err("compact storage does not match the spot".into());
        }
        plan.validate(tree, self.solution(), info.progress)?;
        bytes.extend(key(info.schedule, info.requested));
        bytes.extend((info.estimated_bytes as u64).to_le_bytes());
        bytes.extend(plan.identity());
        let p = info.progress;
        for pair in [p.ev, p.best_response_ev, p.gain] {
            for value in pair {
                bytes.extend(value.to_le_bytes());
            }
        }
        self.encode(bytes)
    }
}

impl Tree {
    /// Reopen [Solved::compact_snapshot] with the original spot and the
    /// requested model. Rebuilds only bounded layout and validation data, so
    /// run off the UI thread. Limit file reads to [crate::navigation::MAX_SNAPSHOT_BYTES] + 1.
    pub fn restore_compact(
        self,
        bytes: &[u8],
        schedule: impl Into<TrainingMethod>,
        requested: Mode,
    ) -> Result<Solved, String> {
        let schedule = schedule.into();
        let mut reader = Reader::open(bytes, self.spot(), FORMAT, MODEL)?;
        reader.expect(
            &key(schedule, requested),
            "compact schedule or sharing mismatch",
        )?;
        let estimated_bytes = usize::try_from(u64::from_le_bytes(reader.take()?))
            .map_err(|_| "invalid compact storage size")?;
        let plan = Projection::new(&self, schedule, requested, estimated_bytes)?;
        reader.expect(&plan.identity(), "compact storage does not match the spot")?;
        let mut pair = || -> Result<_, String> {
            Ok([
                f64::from_le_bytes(reader.take()?),
                f64::from_le_bytes(reader.take()?),
            ])
        };
        let (ev, best_response_ev, gain) = (pair()?, pair()?, pair()?);
        let solution = self.read_report(reader)?;
        let progress = Progress {
            iterations: solution.iterations,
            seconds: solution.seconds,
            exploitability_pct: solution.exploitability_pct,
            ev,
            best_response_ev,
            gain,
        };
        plan.validate(&self, &solution, progress)?;
        let info = CompactInfo {
            schedule,
            requested,
            storage: plan.storage,
            payload_bytes: plan.payload,
            physical_payload_bytes: plan.physical,
            estimated_bytes,
            progress,
        };
        Ok(Solved {
            estimate: info.estimate(solution.tree_nodes, self.spot().max_memory_mb),
            tree: self,
            solution,
            method: Method::Compact(info),
            opening: None,
        })
    }
}

// Average over legal private pairs using the same normalized weights as
// the profile pass. Blocked hands contribute no mass.
fn root_ev(node: &NodeReport, reach: &[f32], live: &[f32]) -> f64 {
    let mut value = 0.;
    let mut mass = 0.;
    for ((row, &own), &opponent) in node.combos.iter().zip(reach).zip(live) {
        let joint = f64::from(own) * f64::from(opponent);
        mass += joint;
        for (&p, ev) in row.strategy.iter().zip(&row.ev) {
            if let Some(v) = ev {
                value += joint * f64::from(p) * f64::from(*v);
            }
        }
    }
    value / mass
}

// Compact model 1's logical workspace. Reconstruct its peak bottom-up
// without allocating training state, building runouts or starting workers.
fn workspace_bytes(layout: &Layout) -> usize {
    let [a, b] = layout.ranges().map(<[_]>::len);
    let n = a.max(b);
    let threads = layout.tree().spot().threads;
    let mut sweep = Board::SCRATCH_BYTES;
    let mut path = vec![0; layout.nodes().len()];
    for (id, node) in layout.nodes().iter().enumerate().rev() {
        path[id] = match &node.kind {
            NodeKind::Decision {
                actions, own_cells, ..
            } => {
                let state = if *own_cells == 0 {
                    0
                } else {
                    2 * own_cells + n
                };
                state
                    + actions
                        .iter()
                        .map(|action| path[action.child])
                        .max()
                        .unwrap()
            }
            NodeKind::Chance {
                child,
                fanout,
                stride,
                ..
            } => {
                let lane = a + b + path[*child];
                // Only the outer chance can use parallel staging.
                if threads > 1
                    && *fanout == 52 - layout.board().len()
                    && (*fanout == 49 || fanout * (stride + a + b) >= 1500 * threads)
                {
                    sweep = threads.min(49) * Board::SCRATCH_BYTES + size_of::<[f64; 49]>();
                    (3 * threads).min(*fanout) * lane + fanout * n
                } else {
                    lane + n
                }
            }
            _ => 0,
        };
    }
    let root = a * layout.tree().decisions()[0].choices.len();
    // Initial reaches, root policy, pass output, mass and three report buffers.
    sweep + (a + b + root + 2 * n + path[0]) * size_of::<f32>() + size_of::<[Vec<f32>; 3]>()
}

struct Projection {
    storage: Mode,
    payload: usize,
    physical: usize,
    nodes: usize,
    initial: [Vec<f32>; 2],
    board: Board,
}

impl Projection {
    fn identity(&self) -> Vec<u8> {
        let mut bytes = vec![u8::from(self.storage == Mode::Suits)];
        bytes.extend((self.payload as u64).to_le_bytes());
        bytes.extend((self.physical as u64).to_le_bytes());
        bytes
    }

    fn new(
        tree: &Tree,
        schedule: TrainingMethod,
        requested: Mode,
        estimated: usize,
    ) -> Result<Self, String> {
        let spot = tree.spot();
        if estimated > spot.max_memory_mb << 20 {
            return Err("compact snapshot exceeds max_memory_mb".into());
        }
        if spot.max_seconds.is_some_and(|t| !t.is_finite() || t <= 0.) {
            return Err("unsupported compact deadline".into());
        }
        let (layout, mut initial) = Trainer::prepare_layout(spot.clone(), || Ok(()))?;
        Trainer::normalize_weights(&mut initial);
        let cards = layout.board();
        let size = layout.estimate();
        let ranges = layout.ranges();
        let mut storage = Mode::Physical;
        let mut payload = size.payload_bytes;
        let mut extra = 0;
        if requested == Mode::Suits && cards.len() < 5 {
            let plan = Plan::new(&layout, requested)?;
            if let Some(id) = layout
                .nodes()
                .iter()
                .position(|n| matches!(n.kind, NodeKind::Chance { .. }))
                && plan.root().edges(id).len() < 52 - cards.len()
            {
                storage = Mode::Suits;
                payload = plan.payload_bytes();
                extra = plan.retained_bytes();
            }
        }
        let payload = schedule.learned_bytes(payload)?;
        let physical = schedule.learned_bytes(size.payload_bytes)?;
        // Validate the saved logical peak before accepting any report rows.
        // Count the two report buffers, runout plans and learned arrays.
        let mut overhead = extra
            + size.template_bytes
            + Runouts::estimate(cards, ranges)?
            + workspace_bytes(&layout)
            + ranges.into_iter().map(size_of_val).sum::<usize>();
        for d in tree.decisions() {
            let cols = d.choices.len();
            let row =
                size_of::<ComboReport>() + 4 + cols * (size_of::<f32>() + size_of::<Option<f32>>());
            overhead += 2
                * (size_of::<NodeReport>()
                    + cols * size_of::<crate::navigation::Action>()
                    + size_of_val(d.line.as_slice())
                    + d.line.iter().map(String::len).sum::<usize>()
                    + ranges[d.player].len() * row);
        }
        if estimated != overhead.saturating_add(payload) {
            return Err("compact estimate does not match the layout and reports".into());
        }
        Ok(Self {
            storage,
            payload,
            physical,
            nodes: size.physical_nodes,
            initial,
            board: Board::new(cards, ranges)?,
        })
    }

    fn validate(&self, tree: &Tree, s: &Solution, p: Progress) -> Result<(), String> {
        metrics(tree, s)?;
        let spot = tree.spot();
        let pot = f64::from(spot.pot);
        let stack = f64::from(spot.stack);
        let tolerance = 1e-5 * pot;
        let slack = 1e-5 * (pot + stack);
        let plausible = |x: f64, margin: f64| (-stack - margin..=pot + stack + margin).contains(&x);
        // A timeout retains the last complete checkpoint, often *before* the limit.
        if s.tree_nodes != self.nodes
            || s.seconds > spot.max_seconds.unwrap_or(60.)
            || (s.stopped == Stop::Deadline && s.iterations == spot.max_iterations)
            || (s.iterations != 1
                && !s.iterations.is_multiple_of(10)
                && s.iterations != spot.max_iterations)
            || p.iterations != s.iterations
            || p.seconds != s.seconds
            || p.exploitability_pct != s.exploitability_pct
            || (p.ev[0] + p.ev[1] - pot).abs() > tolerance
            || 50. * (p.gain[0] + p.gain[1]) / pot != s.exploitability_pct
            || (0..2).any(|i| {
                !plausible(p.ev[i], slack)
                    || !plausible(p.best_response_ev[i], slack)
                    || p.gain[i] < 0.
                    || (p.best_response_ev[i] - p.ev[i] - p.gain[i]).abs() > tolerance
            })
        {
            return Err("inconsistent compact checkpoint measurements".into());
        }

        let total = |weights: &[f32]| weights.iter().copied().map(f64::from).sum::<f64>();
        let mut reach = self.initial.clone();
        let mut mass = vec![0.; reach[0].len().max(reach[1].len())];
        for node in &s.nodes {
            // Replay every prior action in normalized f32 units. Multiplying
            // the reported (rescaled) parent reach loses bits near underflow.
            reach.clone_from(&self.initial);
            for (i, key) in node.line.iter().enumerate() {
                let parent = tree.decision(&node.line[..i])?;
                let k = parent.choice(key)?.column;
                for (w, h) in reach[parent.player]
                    .iter_mut()
                    .zip(&s.nodes[parent.index].combos)
                {
                    *w *= h.strategy[k];
                }
            }
            let hero = node.player;
            let opp = 1 - hero;
            let opponent = (total(&reach[opp]) / total(&self.initial[opp])) as f32;
            if node.opponent_reach != opponent {
                return Err("inconsistent compact opponent reach".into());
            }
            let live = &mut mass[..node.combos.len()];
            self.board.compatible(hero, &reach[opp], live)?;
            if node.line.is_empty() {
                let ev = root_ev(node, &reach[hero], live);
                if !ev.is_finite() || (ev - p.ev[hero]).abs() > slack {
                    return Err("compact root values disagree with the checkpoint".into());
                }
            }
            for (i, row) in node.combos.iter().enumerate() {
                let fraction = f64::from(reach[hero][i]) / f64::from(self.initial[hero][i]);
                let expected = (fraction * f64::from(row.weight)) as f32;
                validate_row(row, expected)?;
                // The trainer divides a rounded f32 counterfactual value by
                // live mass. One subnormal unit can matter on a rare line.
                let margin = slack
                    + f64::from(f32::from_bits(1)) / f64::from(live[i].max(f32::from_bits(1)));
                if (fraction > 0. && expected == 0.)
                    || row.ev[0].is_some() != (live[i] > 0.)
                    || row
                        .ev
                        .iter()
                        .flatten()
                        .any(|&v| !plausible(f64::from(v), margin))
                {
                    return Err("inconsistent compact reach or action values".into());
                }
            }
        }
        Ok(())
    }
}

#[test]
fn reopen_a_provisional_raise_with_subnormal_reaches() -> Result<(), String> {
    let mut spot: crate::Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.oop_range = "KhKs:2e-38,3d3s:1e-38".into();
    spot.river.raise = vec![50.];
    spot.raise_cap = 1;
    spot.max_iterations = 1;
    let tree = || Tree::new(spot.clone());
    let solved = tree()?.solve_compact(Schedule::Hs30, Mode::Suits, &false.into(), |_| {})?;
    let bytes = solved.compact_snapshot()?;
    let saved = tree()?.restore_compact(&bytes, Schedule::Hs30, Mode::Suits)?;
    let id = saved.tree().decision(&["check", "bet:10"])?.index;
    let node = &saved.solution().nodes[id];
    assert!(node.combos.iter().any(|h| h.reach.is_subnormal()));
    assert_eq!(saved.solution().stopped, Stop::Iterations);
    assert_eq!(saved.compact_snapshot()?, bytes);
    // A river has physical storage even when sharing was requested.
    assert!(
        tree()?
            .restore_compact(&bytes, Schedule::Hs30, Mode::Physical)
            .is_err()
    );
    assert!(
        tree()?
            .restore_compact(&bytes, Schedule::Stock, Mode::Suits)
            .is_err()
    );
    assert!(tree()?.restore(&bytes).is_err());
    Ok(())
}

#[test]
fn matching_first_round_reports_still_require_the_same_predictor() -> Result<(), String> {
    let mut spot: crate::Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.max_iterations = 1;
    let tree = || Tree::new(spot.clone());
    let mode = Mode::Physical;
    let solve = |method: TrainingMethod| tree()?.solve_compact(method, mode, &false.into(), |_| {});
    let standard = solve(Schedule::CfrPlus.into())?;
    let predicted = solve(Predictive::PcfrPlus.into())?;
    let bytes = predicted.compact_snapshot()?;
    assert!(
        tree()?
            .restore_compact(&bytes, Predictive::Half, mode)
            .is_err()
    );
    let restored = tree()?.restore_compact(&bytes, Predictive::PcfrPlus, mode)?;
    let (Method::Compact(a), Method::Compact(b)) = (standard.method(), restored.method()) else {
        unreachable!()
    };
    assert_eq!(b.payload_bytes, a.payload_bytes * 3 / 2);
    assert_eq!(b.estimated_bytes, a.estimated_bytes + a.payload_bytes / 2);
    assert_eq!(restored.compact_snapshot()?, bytes);
    Ok(())
}
