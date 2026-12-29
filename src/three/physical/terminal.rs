use super::{Board, Card, Game, check, game::Dense};
use crate::three::physical::{Scan, Stats, Storage};
use std::sync::atomic::AtomicBool;

impl<T: Storage> Game<T> {
    /// At a terminal, price each held hand against the other two ranges.
    /// Supply one entry per starting combo, in [super::Cards::hands] order.
    /// Each reach is the combo's range weight times its owner's probability
    /// of playing the line. Board conflicts are masked here. Each result is
    /// the sum of net ticks times the two opposing reaches, without dividing
    /// by their mass or scaling by the chance of arriving on this board.
    /// The caller supplies three output slices of the same lengths. Ignore
    /// partial results after cancellation.
    pub fn terminal_values(
        &self,
        node: usize,
        board: &[Card],
        reach: [&[f64]; 3],
        out: [&mut [f64]; 3],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        check(cancel)?;
        let block = self
            .map
            .blocks
            .get(node)
            .filter(|b| b.actor.is_none() && b.len == board.len())
            .ok_or("supply a terminal and its betting board")?;
        let board = self.cards().lookup(board).ok_or("invalid terminal board")?;
        for i in 0..3 {
            if reach[i].len() != self.cards().hands[i].len()
                || out[i].len() != reach[i].len()
                || reach[i].iter().any(|v| !(0.0..=1.0).contains(v))
            {
                return Err("use one finite reach in 0–1 and one output per starting hand".into());
            }
        }
        let mut areas = self.table.work(self.stats()).buffers(1);
        self.table
            .leaf(block.first, board, reach, out, areas.first_mut(), cancel)
    }
}
#[derive(Clone, Copy)]
pub struct Load {
    pub(super) visits: u64,
    pub(super) by_hand: bool,
}

impl Load {
    pub(super) fn deals(stats: Stats) -> Self {
        Self {
            visits: stats.visits,
            by_hand: false,
        }
    }

    pub(super) fn bytes(self, workers: usize) -> usize {
        if self.by_hand {
            workers * (size_of::<Scan>() + Scan::HEAP_BYTES)
        } else {
            0
        }
    }

    pub(super) fn buffers(self, workers: usize) -> Vec<Scan> {
        let n = if self.by_hand { workers } else { 0 };
        (0..n).map(|_| Scan::default()).collect()
    }
    pub(super) fn check(self) -> Result<(), String> {
        if self.visits > 500_000_000 {
            let what = if self.by_hand {
                "private hand"
            } else {
                "terminal deal"
            };
            return Err(format!(
                "one pass exceeds 500 million {what} visits. Narrow the ranges or remove a bet size."
            ));
        }
        Ok(())
    }
}

pub trait Leaf {
    fn work(&self, stats: Stats) -> Load {
        Load::deals(stats)
    }

    fn leaf(
        &self,
        terminal: usize,
        board: Board,
        reach: [&[f64]; 3],
        out: [&mut [f64]; 3],
        scan: Option<&mut Scan>,
        cancel: &AtomicBool,
    ) -> Result<(), String>;
}

impl Leaf for Dense {
    fn leaf(
        &self,
        terminal: usize,
        board: Board,
        reach: [&[f64]; 3],
        out: [&mut [f64]; 3],
        _: Option<&mut Scan>,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let end = &self.ends[terminal];
        let deals = self.ranks.deals();
        if let Some(row) = board.showdown() {
            let codes = self.ranks.row(row);
            accumulate(deals, reach, out, cancel, |i| {
                let c = usize::from(codes[i]);
                [end.net[0][c], end.net[1][c], end.net[2][c]]
            })
        } else if let Some(start) = end.runout {
            let begin = start + board.index() * deals.len();
            let pay = &self.early[begin..begin + deals.len()];
            accumulate(deals, reach, out, cancel, |i| pay[i])
        } else {
            // Everyone but one has folded. Any turn card dealt before
            // the folds still blocks all six private cards.
            let mask = board.cards().iter().fold(0u64, |m, &c| m | (1 << c));
            let value = [end.net[0][0], end.net[1][0], end.net[2][0]];
            accumulate(deals, reach, out, cancel, |i| {
                if self.masks[i] & mask == 0 {
                    value
                } else {
                    [0.; 3]
                }
            })
        }
    }
}

fn accumulate(
    deals: &[[u16; 3]],
    [x, y, z]: [&[f64]; 3],
    [a, b, c]: [&mut [f64]; 3],
    cancel: &AtomicBool,
    price: impl Fn(usize) -> [f64; 3],
) -> Result<(), String> {
    a.fill(0.);
    b.fill(0.);
    c.fill(0.);
    let mut i = 0;
    for chunk in deals.chunks(4096) {
        check(cancel)?;
        for &triple in chunk {
            let [u, v, w] = triple.map(usize::from);
            let [p, q, r] = price(i);
            a[u] += p * (y[v] * z[w]);
            b[v] += q * (x[u] * z[w]);
            c[w] += r * (x[u] * y[v]);
            i += 1;
        }
    }
    Ok(())
}
