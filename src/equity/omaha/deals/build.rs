use super::{Combo, Plan, Seat, Street, World};
use crate::equity::omaha::{complete, mask, parse_range, select};
use chop_solver::cards::{Card, parse_board};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Per seat, after canonicalization and public blockers.
pub const MAX_HANDS: usize = 1024;
/// Standard maximum after public and private blockers. See [Scope::Local].
pub const MAX_WORLDS: usize = 1 << 20;
const STACK: usize = 2 << 20;
const LOCAL_BYTES: usize = crate::MAX_SOLVE_MIB << 20;

// Even at the local ceiling, u32 indexes cover all legal worlds.
const _: () =
    assert!(LOCAL_BYTES / (size_of::<World>() + 2 * size_of::<u32>()) < u32::MAX as usize);

/// Choose how a single deal plan is bounded. Both paths preserve all runouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The free functions [shape] and [exact] enforce [MAX_WORLDS].
    Standard,
    /// Admit a larger plan if the build fits the local byte ceiling.
    /// Training and analysis should also account for the retained plan.
    Local,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Workers in a private pool, from 1 to 16.
    pub threads: usize,
    /// Limit on [Estimate::build_bytes]. Both scopes honor this limit.
    pub max_bytes: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            threads: 2,
            max_bytes: 128 << 20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    pub hands: [usize; 2],
    /// Candidate pairs after public blockers, before shared private cards.
    pub pairs: usize,
    pub runouts_per_pair: usize,
    /// Upper bound on legal worlds. Divide the actual count by
    /// runouts_per_pair to recover the number of legal private pairs.
    pub world_bound: usize,
    /// Calls to the Omaha evaluator, sharing identical hands and final boards.
    pub evaluations: usize,
    /// Upper bound on private pair visits, including normalization.
    pub pair_visits: usize,
    /// Maximum plan and retained array payloads.
    pub retained_bytes: usize,
    /// Includes scratch arrays and requested worker stacks. Excludes borrowed
    /// text, bounded parsing, allocator overhead and the Rayon runtime.
    pub build_bytes: usize,
}

type Board = [Card; 5];
type Path = (Board, usize);

struct Input {
    board: Board,
    start: Street,
    hands: [Box<[Combo]>; 2],
    distinct: Vec<[Card; 4]>,
    finals: usize,
    paths: usize,
    estimate: Estimate,
}

// When the cheap rectangular bound is already too large, check which
// private pairs can occur before turning a warning into a refusal.
fn compatible(hands: &[Box<[Combo]>; 2]) -> usize {
    let ip: Vec<_> = hands[1].iter().map(|h| mask(&h.cards)).collect();
    hands[0]
        .iter()
        .map(|h| {
            let dead = mask(&h.cards);
            ip.iter().filter(|&&other| dead & other == 0).count()
        })
        .sum()
}

fn parse(board: &str, ranges: [&str; 2], threads: usize) -> Result<Input, String> {
    if !(1..=16).contains(&threads) {
        return Err("Use 1 to 16 workers.".into());
    }
    if board.len() > 64 || ranges.iter().any(|r| r.len() > 64 << 10) {
        return Err("Use at most 64 board bytes and 64 KiB per Omaha range.".into());
    }
    let mut cards = parse_board(board)?;
    // Unordered boards for ranking, ordered paths before either holding,
    // ordered paths after both holdings, and final boards per single hand.
    let (start, finals, paths, runouts_per_pair, per_hand) = match cards.len() {
        3 => (Street::Flop, 49 * 48 / 2, 49 * 48, 41 * 40, 45 * 44 / 2),
        4 => (Street::Turn, 48, 48, 40, 44),
        5 => (Street::River, 1, 1, 1, 1),
        _ => return Err("Supply a flop, turn or river.".into()),
    };
    cards[..3].sort_unstable();
    let mut board = [0; 5];
    board[..cards.len()].copy_from_slice(&cards);
    let dead = mask(&cards);
    let range = |text| -> Result<_, String> {
        let mut hands = parse_range(text)?;
        hands.retain(|h| mask(&h.cards) & dead == 0);
        if !(1..=MAX_HANDS).contains(&hands.len()) {
            return Err(format!(
                "Use 1 to {MAX_HANDS} hands per seat after board blockers."
            ));
        }
        Ok(hands.into_boxed_slice())
    };
    let hands = [range(ranges[0])?, range(ranges[1])?];
    let counts = hands.each_ref().map(|h| h.len());
    let n = counts.iter().sum::<usize>();
    let mut distinct = Vec::with_capacity(n);
    distinct.extend(hands.iter().flatten().map(|h| h.cards));
    distinct.sort_unstable();
    distinct.dedup();

    // Counts are capped at 1024 hands per seat. Even an over-budget
    // projection must fit before we allocate anything per pair.
    let pairs = counts[0] * counts[1];
    let refine = pairs * runouts_per_pair > MAX_WORLDS;
    let live = if refine { compatible(&hands) } else { pairs };
    let world_bound = live * runouts_per_pair;
    // Wide inputs keep the list of compatible hands only while dealing.
    // The list has at most MAX_HANDS squared entries.
    let pair_bytes = if refine {
        live * size_of::<[u16; 2]>()
    } else {
        0
    };
    let scratch = n * (size_of::<[Card; 4]>() + size_of::<Slot>() + size_of::<u32>())
        + finals * (size_of::<Board>() + distinct.len() * size_of::<u32>())
        + paths * size_of::<Path>()
        + threads * STACK
        + pair_bytes;
    let build_bytes = world_bound
        .checked_mul(size_of::<World>() + 2 * size_of::<u32>())
        .and_then(|bytes| bytes.checked_add(scratch + size_of::<Plan>() + n * size_of::<Combo>()))
        .ok_or("Omaha plan size overflow.")?;
    let estimate = Estimate {
        hands: counts,
        pairs,
        runouts_per_pair,
        world_bound,
        evaluations: distinct.len() * per_hand,
        pair_visits: if refine {
            2 * pairs + live * paths
        } else {
            pairs * (paths + 1)
        },
        retained_bytes: build_bytes - scratch,
        build_bytes,
    };
    Ok(Input {
        board,
        start,
        hands,
        distinct,
        finals,
        paths,
        estimate,
    })
}

/// Project before ranking boards. If the public-only bound exceeds
/// [MAX_WORLDS], count legal private pairs without materializing them.
/// Duplicate holdings use the last weight, as in [crate::equity::omaha::parse_range].
pub fn estimate(board: &str, ranges: [&str; 2], threads: usize) -> Result<Estimate, String> {
    Ok(parse(board, ranges, threads)?.estimate)
}

struct Slot {
    mask: u64,
    rank: usize,
    weight: f64,
}

impl Input {
    fn slots(&self, seat: Seat) -> Vec<Slot> {
        let hands = &self.hands[seat as usize];
        let largest = hands.iter().map(|h| h.weight).fold(0., f64::max);
        hands
            .iter()
            .map(|h| Slot {
                mask: mask(&h.cards),
                rank: self.distinct.binary_search(&h.cards).unwrap(),
                // A common scale per seat cancels during normalization.
                weight: h.weight / largest,
            })
            .collect()
    }

    fn rank(
        &self,
        boards: &[Board],
        threads: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Vec<u32>>, String> {
        let width = self.distinct.len();
        let mut ranks = vec![0u32; boards.len() * width];
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let ranked = pool.install(|| {
            ranks.par_iter_mut().enumerate().try_for_each(|(i, dst)| {
                if cancel.load(Ordering::Relaxed) {
                    return Err(());
                }
                let board = &boards[i / width];
                let hand = self.distinct[i % width];
                if mask(board) & mask(&hand) == 0 {
                    *dst = select(board, hand).0;
                }
                Ok(())
            })
        });
        Ok(ranked.ok().map(|()| ranks))
    }

    fn paths(&self, boards: Vec<Board>) -> Vec<Path> {
        let mut paths = Vec::with_capacity(self.paths);
        for (i, mut board) in boards.into_iter().enumerate() {
            paths.push((board, i));
            if self.start == Street::Flop {
                board.swap(3, 4);
                paths.push((board, i));
            }
        }
        paths.sort_unstable();
        paths
    }
}

struct Support {
    worlds: usize,
    denominator: f64,
    offsets: [Vec<u32>; 2],
}

// Compensated summation in canonical pair order. All compatible pairs
// admit the same number of runouts, so normalize before scoring boards.
fn support(
    oop: &[Slot],
    ip: &[Slot],
    runouts: usize,
    mut legal: Option<&mut Vec<[u16; 2]>>,
    cancel: &AtomicBool,
) -> Result<Option<Support>, String> {
    let mut offsets = [vec![0; oop.len()], vec![0; ip.len()]];
    let mut pairs = 0;
    let mut total = 0.;
    let mut correction = 0.;
    let mut least = f64::INFINITY;
    for (i, a) in oop.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        for (j, b) in ip.iter().enumerate() {
            if a.mask & b.mask != 0 {
                continue;
            }
            if let Some(rows) = legal.as_mut() {
                rows.push([i as u16, j as u16]);
            }
            offsets[0][i] += runouts as u32;
            offsets[1][j] += runouts as u32;
            let weight = a.weight * b.weight;
            least = least.min(weight);
            let delta = weight - correction;
            let sum = total + delta;
            correction = (sum - total) - delta;
            total = sum;
            pairs += 1;
        }
    }
    if pairs == 0 {
        return Err("No compatible pair of Omaha hands.".into());
    }
    let denominator = total * runouts as f64;
    if !least.is_normal() || !(least / denominator).is_normal() {
        return Err("A legal deal weight is too small for reliable probabilities.".into());
    }

    for counts in &mut offsets {
        let mut start = 0;
        for count in counts {
            let n = *count;
            *count = start;
            start += n;
        }
    }
    Ok(Some(Support {
        worlds: pairs * runouts,
        denominator,
        offsets,
    }))
}

impl Estimate {
    fn check_worlds(self, scope: Scope) -> Result<(), String> {
        if scope == Scope::Local && self.build_bytes > LOCAL_BYTES {
            return Err(format!(
                "Omaha deal plan needs up to {} bytes, above the local limit.",
                self.build_bytes
            ));
        }
        if scope == Scope::Standard && self.world_bound > MAX_WORLDS {
            return Err(format!(
                "Up to {} worlds exceed {MAX_WORLDS}. Narrow the ranges.",
                self.world_bound
            ));
        }

        Ok(())
    }
}

/// Exact cardinalities before ranking any five-card board. The private
/// groups are ordered by seat then by street from flop to river.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub start: Street,
    pub estimate: Estimate,
    pub worlds: usize,
    pub groups: [[usize; 3]; 2],
    /// The deal plan retained by the training worker, excluding build scratch.
    pub retained_bytes: usize,
}

/// A hole-card hand and a public prefix count once if at least one
/// compatible opposing hand can produce that prefix. Keep one bit per
/// river for each turn, then union across those opposing hands.
fn visible(
    start: Street,
    dead: u64,
    own: &[Slot],
    other: &[Slot],
    cancel: &AtomicBool,
) -> Option<[usize; 3]> {
    const DECK: u64 = (1 << 52) - 1;
    let mut counts = [0; 3];
    for hand in own {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let mut supported = false;
        let mut next = 0u64;
        let mut rivers = [0u64; 52];
        for rival in other {
            if hand.mask & rival.mask != 0 {
                continue;
            }
            supported = true;
            if start == Street::River {
                break;
            }
            let available = DECK & !(dead | hand.mask | rival.mask);
            next |= available;
            if start == Street::Flop {
                let mut turns = available;
                while turns != 0 {
                    let index = turns.trailing_zeros() as usize;
                    rivers[index] |= available & !(1 << index);
                    turns &= turns - 1;
                }
            }
        }
        if supported {
            counts[0] += 1;
            counts[1] += if start == Street::Flop {
                next.count_ones() as usize
            } else {
                1
            };
            counts[2] += match start {
                Street::Flop => rivers
                    .into_iter()
                    .map(|v| v.count_ones() as usize)
                    .sum::<usize>(),
                Street::Turn => next.count_ones() as usize,
                Street::River => 1,
            };
        }
    }
    Some(counts)
}

/// Count legal ordered worlds and visible groups without building the
/// deal arrays. Apply the same numeric and world limits as [exact].
pub fn shape(
    board: &str,
    ranges: [&str; 2],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Shape>, String> {
    Scope::Standard.shape(board, ranges, threads, cancel)
}

fn shape_in(
    scope: Scope,
    board: &str,
    ranges: [&str; 2],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Shape>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let input = parse(board, ranges, threads)?;
    let e = input.estimate;
    e.check_worlds(scope)?;
    let oop = input.slots(Seat::Oop);
    let ip = input.slots(Seat::Ip);
    let Some(info) = support(&oop, &ip, e.runouts_per_pair, None, cancel)? else {
        return Ok(None);
    };
    let dead = mask(&input.board[..input.start as usize]);
    let count = |own: &[Slot], other: &[Slot]| visible(input.start, dead, own, other, cancel);
    let Some(a) = count(&oop, &ip) else {
        return Ok(None);
    };
    let Some(b) = count(&ip, &oop) else {
        return Ok(None);
    };
    let retained_bytes = e.retained_bytes
        - (e.world_bound - info.worlds) * (size_of::<World>() + 2 * size_of::<u32>());
    Ok(Some(Shape {
        start: input.start,
        estimate: e,
        worlds: info.worlds,
        groups: [a, b],
        retained_bytes,
    }))
}

/// Enumerate all legal ordered worlds. Each pair has mass proportional
/// to the product of its frequencies, split equally among its runouts. Reject
/// relative pair mass or final probability below normal f64 precision.
/// Cancellation returns Ok(None) without publishing a partial plan.
pub fn exact(
    board: &str,
    ranges: [&str; 2],
    options: Options,
    cancel: &AtomicBool,
) -> Result<Option<Plan>, String> {
    Scope::Standard.exact(board, ranges, options, cancel)
}

fn exact_in(
    scope: Scope,
    board: &str,
    ranges: [&str; 2],
    options: Options,
    cancel: &AtomicBool,
) -> Result<Option<Plan>, String> {
    let cancelled = || cancel.load(Ordering::Relaxed);
    if cancelled() {
        return Ok(None);
    }
    let input = parse(board, ranges, options.threads)?;
    let e = input.estimate;
    e.check_worlds(scope)?;
    if e.build_bytes > options.max_bytes {
        return Err(format!(
            "Omaha deal plan needs up to {} bytes, budget is {}.",
            e.build_bytes, options.max_bytes
        ));
    }
    let oop = input.slots(Seat::Oop);
    let ip = input.slots(Seat::Ip);
    let mut legal = (e.pairs * e.runouts_per_pair > MAX_WORLDS)
        .then(|| Vec::with_capacity(e.world_bound / e.runouts_per_pair));
    let Some(mut support) = support(&oop, &ip, e.runouts_per_pair, legal.as_mut(), cancel)? else {
        return Ok(None);
    };
    let mut boards = Vec::with_capacity(input.finals);
    complete(input.board, input.start as usize, 0, &mut boards);
    let Some(ranks) = input.rank(&boards, options.threads, cancel)? else {
        return Ok(None);
    };
    if cancelled() {
        return Ok(None);
    }
    let width = input.distinct.len();
    let mut worlds = Vec::with_capacity(support.worlds);
    let mut members = [vec![0; support.worlds], vec![0; support.worlds]];
    for (board, row) in input.paths(boards) {
        let scores = &ranks[row * width..][..width];
        let mut add = |i: usize, j: usize| {
            let a = &oop[i];
            let b = &ip[j];
            let left = scores[a.rank];
            let right = scores[b.rank];
            if left != 0 && right != 0 {
                // Stable by holding within each seat. Every visible prefix
                // is contiguous because paths arrive in public card order.
                for (seat, hand) in [i, j].into_iter().enumerate() {
                    let next = &mut support.offsets[seat][hand];
                    members[seat][*next as usize] = worlds.len() as u32;
                    *next += 1;
                }
                worlds.push(World {
                    hands: [i as u16, j as u16],
                    board,
                    probability: a.weight * b.weight / support.denominator,
                    order: left.cmp(&right),
                });
            }
        };
        if let Some(ref pairs) = legal {
            for chunk in pairs.chunks(1024) {
                if cancelled() {
                    return Ok(None);
                }
                for &[i, j] in chunk {
                    add(i as usize, j as usize);
                }
            }
        } else {
            for (i, a) in oop.iter().enumerate() {
                if cancelled() {
                    return Ok(None);
                }
                if scores[a.rank] == 0 {
                    continue;
                }
                for (j, b) in ip.iter().enumerate() {
                    if a.mask & b.mask == 0 {
                        add(i, j);
                    }
                }
            }
        }
    }

    debug_assert_eq!(worlds.len(), support.worlds);
    Ok((!cancelled()).then_some(Plan {
        scope,
        start: input.start,
        hands: input.hands,
        worlds,
        members,
    }))
}

impl Scope {
    /// Like [shape], applying the selected limit before counting visible groups.
    pub fn shape(
        self,
        board: &str,
        ranges: [&str; 2],
        threads: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Shape>, String> {
        shape_in(self, board, ranges, threads, cancel)
    }
    /// Like [exact], applying the selected limit before ranking or allocating the deal arrays.
    pub fn exact(
        self,
        board: &str,
        ranges: [&str; 2],
        options: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Plan>, String> {
        exact_in(self, board, ranges, options, cancel)
    }
}
