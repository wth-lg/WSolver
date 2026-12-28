use super::{CHECK_EVERY, Combo, Deal, Hand, Row, Spot, Values, prepare, sizes};
use crate::equity::omaha::sweep::Ranked;
use std::mem::size_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Traversal {
    Pairs,
    Sweep,
}

#[derive(Debug, Clone, Copy)]
pub struct Plan {
    pub board: [super::Card; 5],
    /// Board-compatible holdings, before removing cross-seat conflicts.
    pub hands: [usize; 2],
    pub candidates: u64,
    /// Distinct amounts after applying the effective stack.
    pub sizes: usize,
    pub traversal: Traversal,
    /// Largest permitted horizon, including the final gap check.
    pub max_iterations: u32,
    /// Pair-size visits or hand-action visits, according to traversal.
    pub visits: u64,
    /// Estimate for engine buffers and result payload. Excludes allocator
    /// overhead, text, thread stacks, the application and OS memory.
    pub estimated_bytes: usize,
}

const PAIRS: u64 = 200_000_000;
const HANDS: u64 = 2_000_000_000;

/// Inspect ranges and work before ranking hands or starting the workers.
/// The returned plan can describe a request over budget. It does not
/// guarantee a legal deal between the two ranges.
pub fn plan(spot: Spot<'_>, rounds: u32) -> Result<Plan, String> {
    let sizes = sizes(spot)?.len();
    if !(1..=100_000).contains(&rounds) {
        return Err("expected 1 to 100000 rounds".into());
    }
    let deal = prepare(spot)?;
    Ok(deal.plan(sizes, spot.ip_only, rounds))
}

impl Deal {
    pub(super) fn plan(&self, sizes: usize, ip_only: bool, rounds: u32) -> Plan {
        let hands = self.hands.each_ref().map(Vec::len);
        let candidates = hands[0] as u64 * hands[1] as u64;
        let direct = candidates * 2 * sizes as u64;
        let compact = candidates <= 65_536 && hands.into_iter().all(|n| n <= 1024);
        let passes = u64::from(rounds + rounds.div_ceil(CHECK_EVERY));
        let bets = [if ip_only { 0 } else { sizes }, sizes];
        let lanes = 1 + bets[0] + bets[1];
        let count = hands[0] + hands[1];
        let sweep = 2 * count as u64 * lanes as u64;
        let mut available = HANDS / sweep;
        if compact {
            available = available.max(PAIRS / direct);
        }
        // r + ceil(r / interval) <= available iff
        // r <= floor(available * interval / (interval + 1)).
        let interval = u64::from(CHECK_EVERY);
        let max_iterations = (available * interval / (interval + 1)).min(100_000) as u32;
        let (traversal, visits, scratch) = if compact && direct * passes <= PAIRS {
            // Both directions, with spare capacity for each adjacency list.
            (
                Traversal::Pairs,
                direct * passes,
                64 * candidates as usize + 96 * count,
            )
        } else {
            // Two subset tables plus entries, rank ties and outcomes per
            // lane. Allow spare capacity when switching between seats.
            let width = hands[0].max(hands[1]);
            let scratch = lanes * (2 * 23_479 * size_of::<u128>() + 144 * width) + 24 * count;
            (Traversal::Sweep, sweep * passes, scratch)
        };
        let common = count * (size_of::<Combo>() + size_of::<Hand>() + size_of::<Values>())
            + self.blocked.len() * size_of::<Combo>();
        let mut rows = 0;
        for i in 0..2 {
            let replies = bets[1 - i];
            rows += hands[i]
                * ((1 + replies) * size_of::<Row>()
                    + (1 + bets[i] + 2 * replies) * 2 * size_of::<f64>());
        }
        // Drop the traversal before constructing public action rows.
        let estimated_bytes = common + (count * size_of::<Ranked>() + scratch).max(rows);
        Plan {
            board: self.board,
            hands,
            candidates,
            sizes,
            traversal,
            max_iterations,
            visits,
            estimated_bytes,
        }
    }
}
