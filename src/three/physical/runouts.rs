//! Average a forced settlement without allocating a private-deal table.
use super::{Board, BoardRanks, Card, Cards, RankCost, Scan, TerminalPay, check, orders::STACK};
use rayon::prelude::*;
use std::sync::atomic::AtomicBool;

/// A rank list for each distinct final board. Betting histories still use
/// ordered turn and river cards. Only hand strengths use the shared key.
pub struct Runouts {
    pub(super) cards: Cards,
    ranks: Vec<BoardRanks>,
}

impl Cards {
    /// Maximum payload for [Cards::runouts]. The separate [Scan] belongs to the caller.
    pub fn runout_cost(&self, workers: usize) -> Result<RankCost, String> {
        if !(1..=32).contains(&workers) {
            return Err("use 1–32 ranking workers".into());
        }
        let final_boards = self.boards(5) / if self.root.len() == 3 { 2 } else { 1 };
        let n = self.hands.iter().map(Vec::len).sum();
        let retained_bytes =
            size_of::<Runouts>() + self.input_bytes() + final_boards * BoardRanks::bytes(n);
        let threads = workers.min(final_boards);
        Ok(RankCost {
            final_boards,
            comparisons: final_boards * n,
            retained_bytes,
            build_bytes: retained_bytes + if threads > 1 { threads * STACK } else { 0 },
        })
    }

    /// Prepare every final board once. The budget covers ranks, cards and
    /// the private worker pool stacks, excluding runtime and allocator overhead.
    pub fn runouts(
        self,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Runouts, String> {
        check(cancel)?;
        let cost = self.runout_cost(workers)?;
        if !(1..=4096).contains(&memory_mib) || cost.build_bytes > memory_mib << 20 {
            return Err(format!(
                "ranking these hands needs {} MiB. Use 1–4096 MiB or narrow the ranges.",
                cost.build_bytes.div_ceil(1 << 20)
            ));
        }
        let sizes = self.hands.each_ref().map(Vec::len);
        let mut ranks: Vec<_> = (0..cost.final_boards)
            .map(|_| BoardRanks::empty(sizes))
            .collect();
        let build = |(id, slot): (usize, &mut BoardRanks)| -> Result<(), String> {
            check(cancel)?;
            *slot = BoardRanks::new(&self, self.final_board(id).cards(), cancel)?;
            Ok(())
        };
        let threads = workers.min(ranks.len());
        if threads == 1 {
            ranks.iter_mut().enumerate().try_for_each(build)?;
        } else {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .stack_size(STACK)
                .build()
                .map_err(|e| e.to_string())?
                .install(|| ranks.par_iter_mut().enumerate().try_for_each(build))?;
        }
        Ok(Runouts { cards: self, ranks })
    }
}

impl Runouts {
    pub fn cards(&self) -> &Cards {
        &self.cards
    }

    /// Net tick sums as in [Cards::showdown_values], averaging every
    /// remaining public card after this prefix. Include the entered board.
    /// Forced cards block every private hand, even after it folds.
    /// Discard partial outputs on cancellation.
    pub fn values(
        &self,
        pay: &TerminalPay,
        board: &[Card],
        scan: &mut Scan,
        reach: [&[f64]; 3],
        out: [&mut [f64]; 3],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        check(cancel)?;
        let b = self
            .cards
            .lookup(board)
            .ok_or("supply the public cards in deal order")?;
        self.ranks[0].validate(reach, &out)?;
        self.price(pay, b, scan, reach, out, cancel)
    }

    pub(super) fn price(
        &self,
        pay: &TerminalPay,
        b: Board,
        scan: &mut Scan,
        reach: [&[f64]; 3],
        mut out: [&mut [f64]; 3],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        for lane in &mut out {
            lane.fill(0.);
        }
        if let Some(i) = b.showdown() {
            return self.ranks[i].accumulate(pay, scan, reach, out, cancel);
        }
        if pay.fixed {
            let pool = &mut scan.all;
            let live = |cards: [Card; 2]| !cards.iter().any(|v| b.cards().contains(v));
            pool.reset();
            for (s, hands) in self.cards.hands.iter().enumerate() {
                for (h, &w) in hands.iter().zip(reach[s]) {
                    if live(h.cards) {
                        pool.add(s, h.cards, w);
                    }
                }
            }
            for (s, lane) in out.iter_mut().enumerate() {
                check(cancel)?;
                for (h, v) in self.cards.hands[s].iter().zip(lane.iter_mut()) {
                    if live(h.cards) {
                        *v = pay.coeff[s][0][0] * pool.opponents(s, h.cards);
                    }
                }
            }
            return Ok(());
        }
        // No more actions. The flop needs each unordered pair once.
        // For a known turn, only visit its own 48 candidate rivers.
        let flop = b.cards().len() == 3;
        let (count, legal) = if flop {
            (self.ranks.len(), 903.)
        } else {
            (48, 42.)
        };
        for j in 0..count {
            check(cancel)?;
            let i = if flop {
                j
            } else {
                self.cards
                    .board(5, 48 * b.index() + j)
                    .unwrap()
                    .showdown()
                    .unwrap()
            };
            self.ranks[i].accumulate(pay, scan, reach, out.each_mut().map(|v| &mut **v), cancel)?;
        }
        for v in out.into_iter().flatten() {
            *v /= legal;
        }
        Ok(())
    }
}
