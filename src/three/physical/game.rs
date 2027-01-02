use super::{Cards, Columns, Layout, Orders, RankCost, Stats, check, layout::Map, orders::ORDERS};
use crate::table::streets::Tree;
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, Debug)]
pub struct GameCost {
    pub ranks: RankCost,
    /// Comparisons to combine while dealing out early all-ins.
    pub runout_work: u64,
    /// Public tree, cards, showdown orders and terminal payouts.
    pub retained_bytes: usize,
    /// Larger of parallel ranking and final storage. Excludes allocator
    /// overhead, runtime state and any future training or evaluation.
    pub build_bytes: usize,
}

/// Immutable postflop game in integer ticks, before learning.
pub struct Game<T = Dense> {
    pub(super) retained_bytes: usize,
    pub(super) map: Map,
    pub(super) table: T,
}

/// Precomputed orders, blockers and runouts for each legal private deal.
pub struct Dense {
    pub(super) ranks: Orders,
    pub(super) masks: Vec<u64>,
    pub(super) ends: Vec<End>,
    pub(super) early: Vec<[f64; 3]>,
}

pub(super) struct End {
    // The last column is zero for a blocked hand on the river.
    pub(super) net: [[f64; 14]; 3],
    pub(super) runout: Option<usize>,
}

impl Layout {
    pub fn game_cost(&self, workers: usize) -> Result<GameCost, String> {
        let ranks = self.cards.rank_cost(workers)?;
        let mut leaves = 0;
        let mut runout_work = 0;
        for (i, b) in self.map.blocks.iter().enumerate() {
            if b.actor.is_some() {
                continue;
            }
            leaves += 1;
            if b.len < 5 && self.tree().node(i).unwrap().live_mask().count_ones() > 1 {
                let n = if b.len == 3 {
                    ranks.final_boards
                } else {
                    self.cards.boards(5)
                };
                runout_work += n as u64 * self.cards.triples as u64;
            }
        }
        let stats = self.stats();
        let entries = self.cards.triples * stats.runouts;
        let buffers = leaves * size_of::<End>()
            + entries * size_of::<[f64; 3]>()
            + self.cards.triples * size_of::<u64>();
        let headers = size_of::<Game>() - size_of::<Map>() - size_of::<Orders>();
        let retained_bytes = ranks.retained_bytes + stats.geometry_bytes + headers + buffers;
        let build_bytes = retained_bytes.max(stats.geometry_bytes + ranks.build_bytes);
        Ok(GameCost {
            ranks,
            runout_work,
            retained_bytes,
            build_bytes,
        })
    }

    /// Precompute exact conditional payouts on any contested early end.
    /// The limits apply to the whole immutable game, before strategy buffers.
    pub fn compile(
        self,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Game, String> {
        check(cancel)?;
        let cost = self.game_cost(workers)?;
        if !(1..=crate::MAX_SOLVE_MIB).contains(&memory_mib) || cost.build_bytes > memory_mib << 20
        {
            return Err(format!(
                "the public tree and terminal tables need {} MiB. Use 1–8192 MiB or narrow the ranges.",
                cost.build_bytes.div_ceil(1 << 20)
            ));
        }
        if cost.runout_work > 500_000_000 {
            return Err("more than 500 million runout comparisons. Narrow the ranges or reduce the all-in menu.".into());
        }
        let mut map = self.map;
        let ranks = self.cards.rank(workers, memory_mib, cancel)?;
        let mut masks = Vec::with_capacity(ranks.deals.len());
        for chunk in ranks.deals.chunks(4096) {
            check(cancel)?;
            masks.extend(chunk.iter().map(|ids| {
                let mut mask = 0;
                for (seat, &id) in ids.iter().enumerate() {
                    let [a, b] = ranks.cards.hands[seat][usize::from(id)].cards;
                    mask |= (1u64 << a) | (1u64 << b);
                }
                mask
            }));
        }
        let mut ends = Vec::with_capacity(map.blocks.iter().filter(|b| b.actor.is_none()).count());
        let mut early = Vec::with_capacity(map.stats.runouts * ranks.deals.len());
        for (i, b) in map.blocks.iter_mut().enumerate() {
            if b.actor.is_some() {
                continue;
            }
            check(cancel)?;
            let node = map.tree.node(i).unwrap();
            let mut net = [[0.; 14]; 3];
            for (col, order) in ORDERS.iter().enumerate() {
                let values = node.settle(order)?.net;
                for seat in 0..3 {
                    net[seat][col] = values[seat] as f64;
                }
            }
            let runout = if b.len < 5 && node.live_mask().count_ones() > 1 {
                let start = early.len();
                run_out(&ranks, &net, b.len, &mut early, cancel)?;
                Some(start)
            } else {
                None
            };
            b.first = ends.len();
            ends.push(End { net, runout });
        }
        Ok(Game {
            retained_bytes: cost.retained_bytes,
            map,
            table: Dense {
                ranks,
                masks,
                ends,
                early,
            },
        })
    }
}

// At a flop showdown no player acts between the two cards. Every unordered
// pair has two orders. On a turn only the 42 rivers outside all hands count.
fn run_out(
    ranks: &Orders,
    net: &[[f64; 14]; 3],
    len: usize,
    early: &mut Vec<[f64; 3]>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let cards = &ranks.cards;
    let (rows, legal) = if len == 3 { (1176, 903.) } else { (48, 42.) };
    for prefix in 0..cards.boards(len) {
        let start = early.len();
        early.resize(start + cards.triples, [0.; 3]);
        let entries = &mut early[start..];
        for r in 0..rows {
            let key = if len == 3 {
                r
            } else {
                cards.board(5, prefix * 48 + r).unwrap().showdown().unwrap()
            };
            for (chunk, codes) in entries.chunks_mut(4096).zip(ranks.row(key).chunks(4096)) {
                check(cancel)?;
                for (pay, &code) in chunk.iter_mut().zip(codes) {
                    for s in 0..3 {
                        pay[s] += net[s][usize::from(code)];
                    }
                }
            }
        }
        for pay in entries {
            for v in pay {
                *v /= legal;
            }
        }
    }
    Ok(())
}

/// A sealed choice of private card representation. Betting, strategy
/// indexing and regret updates are independent of this choice.
pub trait Storage:
    Sync + Send + super::terminal::Leaf + super::profile::Condition + super::read::Observe
{
    fn cards(&self) -> &Cards;
    fn mass(&self) -> f64;
}
impl Storage for Dense {
    fn cards(&self) -> &Cards {
        self.ranks.cards()
    }
    fn mass(&self) -> f64 {
        self.ranks.mass()
    }
}

impl<T: Storage> Game<T> {
    pub fn cards(&self) -> &Cards {
        self.table.cards()
    }
    /// Total weight of all legal private deals on the starting board.
    pub fn mass(&self) -> f64 {
        self.table.mass()
    }
    pub fn tree(&self) -> &Tree {
        &self.map.tree
    }
    pub fn stats(&self) -> Stats {
        self.map.stats
    }
    pub fn stacks(&self) -> [u32; 3] {
        self.map.stacks
    }

    pub fn columns(&self, node: usize, board: &[super::Card]) -> Option<Columns> {
        self.map.columns(self.cards(), node, board)
    }
}

impl Game {
    pub fn orders(&self) -> &Orders {
        &self.table.ranks
    }

    /// Net ticks from the entered street given one private triple. Supply
    /// the terminal's betting board only. Future forced cards are averaged.
    /// Returns None for a decision, blocked deal or invalid key.
    pub fn payout(&self, node: usize, board: &[super::Card], deal: usize) -> Option<[f64; 3]> {
        let b = *self.map.blocks.get(node)?;
        if b.actor.is_some() || b.len != board.len() {
            return None;
        }
        let public = self.cards().lookup(board)?;
        self.table.payout(b.first, public, deal)
    }
}

impl Dense {
    pub(super) fn payout(
        &self,
        terminal: usize,
        public: super::Board,
        deal: usize,
    ) -> Option<[f64; 3]> {
        let mask = *self.masks.get(deal)?;
        if public.cards().iter().any(|&c| mask & (1 << c) != 0) {
            return None;
        }
        let end = &self.ends[terminal];
        // A report supplies an actual river even if betting ended earlier.
        if public.showdown().is_none()
            && let Some(start) = end.runout
        {
            return Some(self.early[start + public.index() * self.ranks.cards.triples + deal]);
        }
        let order = public
            .showdown()
            .map_or(0, |id| usize::from(self.ranks.row(id)[deal]));
        Some([0, 1, 2].map(|seat| end.net[seat][order]))
    }
}
