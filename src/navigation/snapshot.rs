//! Local report format v1. Little-endian integers and IEEE float bits.
//! Header (magic, u16 format, u16 model), exact spot identity, stop/iterations/
//! gap/seconds/tree size, then the decisions in native order. Each decision
//! has its identity, opponent reach and a row per legal starting combo. Rows
//! hold four ASCII card bytes, weight, reach, strategy and optional action EVs.
//! A trailing FNV-1a checksum detects accidental damage, without authentication.

mod identity;

use super::{Combo, Decision, Solved, Tree, card_name, parse_board, parse_range};
use crate::{Solution, Stop};
use chop_solver::solve::{ComboReport, NodeReport};

/// Cap a local file read at this many bytes plus one to detect oversized files.
pub const MAX_SNAPSHOT_BYTES: usize = 8 << 20;
const MAGIC: &[u8] = b"WSOL";
const FORMAT: u16 = 1;
// chop-solver 0.7.0. Bump on changes to solver semantics, report order or units.
const MODEL: u16 = 1;

fn checksum(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

impl Solved {
    /// Save a local report for [Tree::restore], including provisional results.
    /// Keep the original inputs separately. No training state is saved.
    /// Version 1 excludes locks and `root_values`.
    pub fn snapshot(&self) -> Result<Vec<u8>, String> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(FORMAT.to_le_bytes());
        bytes.extend(MODEL.to_le_bytes());
        bytes.extend(identity::spot(self.tree.spot())?);
        let s = self.solution();
        validate(self.tree(), s)?;
        bytes.push(match s.stopped {
            Stop::Target => 0,
            Stop::Iterations => 1,
            Stop::Deadline => 2,
        });
        bytes.extend(s.iterations.to_le_bytes());
        bytes.extend(s.exploitability_pct.to_le_bytes());
        bytes.extend(s.seconds.to_le_bytes());
        bytes.extend((s.tree_nodes as u64).to_le_bytes());
        for (node, report) in self.tree.decisions.iter().zip(&s.nodes) {
            bytes.extend(identity::decision(node, report.combos.len()));
            bytes.extend(report.opponent_reach.to_le_bytes());
            for row in &report.combos {
                bytes.extend(row.cards.as_bytes());
                bytes.extend(row.weight.to_le_bytes());
                bytes.extend(row.reach.to_le_bytes());
                for p in &row.strategy {
                    bytes.extend(p.to_le_bytes());
                }
                // Native action values are all absent when there is no opponent.
                bytes.push(u8::from(row.ev[0].is_some()));
                for ev in row.ev.iter().flatten() {
                    bytes.extend(ev.to_le_bytes());
                }
            }
            check_size(bytes.len() + 8)?;
        }
        bytes.extend(checksum(&bytes).to_le_bytes());
        Ok(bytes)
    }
}

fn check_size(len: usize) -> Result<(), String> {
    if len > MAX_SNAPSHOT_BYTES {
        return Err("snapshot exceeds 8 MiB".into());
    }
    Ok(())
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (value, rest) = self.0.split_first_chunk().ok_or("truncated snapshot")?;
        self.0 = rest;
        Ok(*value)
    }

    fn expect(&mut self, bytes: &[u8], error: &str) -> Result<(), String> {
        self.0 = self.0.strip_prefix(bytes).ok_or(error)?;
        Ok(())
    }

    fn float(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take()?))
    }

    fn node(&mut self, node: &Decision, hands: &[Combo]) -> Result<NodeReport, String> {
        self.expect(
            &identity::decision(node, hands.len()),
            "snapshot decision or action mismatch",
        )?;
        let opponent_reach = self.float()?;
        let mut combos = Vec::with_capacity(hands.len());
        for hand in hands {
            let [a, b] = hand.cards.map(card_name);
            let cards = a + &b;
            self.expect(cards.as_bytes(), "snapshot hand mismatch")?;
            self.expect(&hand.weight.to_le_bytes(), "snapshot weight mismatch")?;
            let reach = self.float()?;
            let strategy = node
                .choices
                .iter()
                .map(|_| self.float())
                .collect::<Result<_, _>>()?;
            let ev = match self.take()? {
                [0] => vec![None; node.choices.len()],
                [1] => node
                    .choices
                    .iter()
                    .map(|_| self.float().map(Some))
                    .collect::<Result<_, _>>()?,
                _ => return Err("invalid snapshot EV tag".into()),
            };
            combos.push(ComboReport {
                cards,
                weight: hand.weight,
                reach,
                strategy,
                ev,
            });
        }
        Ok(NodeReport {
            line: node.line.clone(),
            player: node.player,
            actions: node.choices.iter().map(|c| c.action).collect(),
            opponent_reach,
            combos,
        })
    }
}

impl Tree {
    /// Reopen a local [Solved::snapshot] without training. Use the same spot,
    /// including exact board and range text, future menus and resource limits.
    /// This reruns the bounded tree estimator, so call it off the UI thread.
    pub fn restore(self, bytes: &[u8]) -> Result<Solved, String> {
        check_size(bytes.len())?;
        let (payload, saved) = bytes.split_last_chunk().ok_or("truncated snapshot")?;
        let mut reader = Reader(payload);
        reader.expect(MAGIC, "not a WSolver snapshot")?;
        reader.expect(&FORMAT.to_le_bytes(), "unsupported snapshot format")?;
        reader.expect(&MODEL.to_le_bytes(), "incompatible snapshot solver model")?;
        if checksum(payload) != u64::from_le_bytes(*saved) {
            return Err("snapshot checksum mismatch".into());
        }
        let spot = self.spot();
        reader.expect(
            &identity::spot(spot)?,
            "snapshot belongs to a different spot",
        )?;
        let stopped = match reader.take()? {
            [0] => Stop::Target,
            [1] => Stop::Iterations,
            [2] => Stop::Deadline,
            _ => return Err("unknown snapshot stop reason".into()),
        };
        let iterations = u32::from_le_bytes(reader.take()?);
        let exploitability_pct = f64::from_le_bytes(reader.take()?);
        let seconds = f64::from_le_bytes(reader.take()?);
        let tree_nodes = usize::try_from(u64::from_le_bytes(reader.take()?))
            .map_err(|_| "invalid snapshot tree size")?;
        let board = parse_board(&spot.board)?;
        let ranges = [
            parse_range(&spot.oop_range, &board)?,
            parse_range(&spot.ip_range, &board)?,
        ];
        let nodes = self
            .decisions
            .iter()
            .map(|d| reader.node(d, &ranges[d.player]))
            .collect::<Result<_, _>>()?;
        if !reader.0.is_empty() {
            return Err("trailing snapshot data".into());
        }
        let solution = Solution {
            stopped,
            iterations,
            exploitability_pct,
            seconds,
            tree_nodes,
            nodes,
            root_values: None,
        };
        validate(&self, &solution)?;
        let estimate = crate::estimate(spot.clone())?;
        if !estimate.fits || tree_nodes != estimate.tree_nodes {
            return Err("snapshot tree size or budget mismatch".into());
        }
        Ok(Solved {
            tree: self,
            estimate,
            solution,
        })
    }
}

fn validate(tree: &Tree, s: &Solution) -> Result<(), String> {
    let spot = tree.spot();
    let hit = s.exploitability_pct <= f64::from(spot.target_exploitability);
    if !s.seconds.is_finite()
        || s.seconds < 0.
        || !s.exploitability_pct.is_finite()
        || s.exploitability_pct < 0.
        || !(1..=spot.max_iterations).contains(&s.iterations)
        || (s.stopped == Stop::Target) != hit
        || (s.stopped == Stop::Iterations && s.iterations != spot.max_iterations)
        || (s.stopped == Stop::Deadline && s.seconds < spot.max_seconds.unwrap_or(60.))
    {
        return Err("inconsistent snapshot stop or metrics".into());
    }
    for node in &s.nodes {
        if !(0.0..=1.).contains(&node.opponent_reach) {
            return Err("invalid snapshot opponent reach".into());
        }
        for row in &node.combos {
            if !(0.0..=row.weight).contains(&row.reach)
                || row.strategy.iter().any(|p| !(0.0..=1.).contains(p))
                || (row.strategy.iter().sum::<f32>() - 1.).abs() > 2e-6
                || row.ev.iter().any(|value| {
                    value.is_some() != row.ev[0].is_some() || value.is_some_and(|x| !x.is_finite())
                })
            {
                return Err("invalid snapshot reach, strategy or EV".into());
            }
        }
    }
    Ok(())
}
