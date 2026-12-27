use super::{Outcome, Record, filter::Hit};
use crate::history::Kind;
use std::collections::{BTreeMap, HashSet};

#[derive(Default, Clone, Copy)]
pub(super) struct Net {
    pub cents: i64,
    pub bb: f64,
}

pub(super) struct Row {
    pub hit: Hit,
    pub blind: i64,
    pub delta: Net,
    pub running: Net,
}

#[derive(Default)]
pub(super) struct Level {
    pub hands: usize,
    pub net: Net,
}

#[derive(Default)]
pub(super) struct Report {
    pub hands: Vec<Row>,
    pub levels: Vec<((i64, i64), Level)>,
    pub net: Net,
    pub rake: i64,
    pub voluntary: usize,
    pub raised: usize,
    pub errors: usize,
    pub duplicates: usize,
    pub missing: usize,
    pub matched: usize,
}

impl Report {
    pub fn new(records: &[Record], hits: &[Hit]) -> Self {
        let mut report = Self {
            matched: hits.len(),
            ..Self::default()
        };
        let mut seen = HashSet::new();
        let (mut whole, mut fraction) = (0_i64, 0_f64);
        let mut levels = BTreeMap::<_, Level>::new();
        let mut selected = hits.iter().peekable();
        for (i, record) in records.iter().enumerate() {
            let hit = selected.next_if(|h| h.index == i);
            let (Outcome::Replayed { hand }, Some(id)) = (&record.outcome, &record.id) else {
                report.errors += usize::from(hit.is_some());
                continue;
            };
            // The first replayable copy owns the ID, even outside the filter.
            let first = seen.insert(id.trim_start_matches('0'));
            let Some(&hit) = hit else { continue };
            if !first {
                report.duplicates += 1;
                continue;
            }
            let (Some(hero), Some(cents)) = (hand.hero, hand.hero_net) else {
                report.missing += 1;
                continue;
            };
            let delta = Net {
                cents,
                bb: cents as f64 / hand.big_blind as f64,
            };
            report.net.cents += cents;
            // Keep whole blinds exact so a large swing cannot swallow a small result.
            // Only the bounded fractional division and addition introduce roundoff.
            let blind = hand.big_blind;
            whole += cents / blind;
            fraction += (cents % blind) as f64 / blind as f64;
            whole += fraction.round() as i64;
            fraction -= fraction.round();
            let roundoff = 2. * f64::EPSILON * (report.hands.len() + 1) as f64;
            report.net.bb = whole as f64
                + if fraction.abs() <= roundoff {
                    0.
                } else {
                    fraction
                };
            report.rake += hand.rake;
            report.hands.push(Row {
                hit,
                blind: hand.big_blind,
                delta,
                running: report.net,
            });

            let level = levels
                .entry((hand.small_blind, hand.big_blind))
                .or_default();
            level.hands += 1;
            level.net.cents += cents;
            level.net.bb = level.net.cents as f64 / hand.big_blind as f64;

            let mut actions = hand.streets[0].actions.iter().filter(|a| a.seat == hero);
            let raised = actions
                .clone()
                .any(|a| matches!(a.kind, Kind::Raise { .. }));
            report.raised += usize::from(raised);
            report.voluntary +=
                usize::from(raised || actions.any(|a| matches!(a.kind, Kind::Call)));
        }
        report.levels = levels.into_iter().collect();
        report
    }
}
