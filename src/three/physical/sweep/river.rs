//! Decision-only parallelism for broad river scans. An action and all
//! descendants occupy one continuous slice in the public tree layout.
use super::{Board, Play, Scratch, Storage, Sweep};

// A study can start on the flop but skip the first two betting streets.
// Its first decision is on the river after a chance block of 2,352 boards.
pub(super) fn single_board(map: &super::Map) -> bool {
    let root = map.blocks[0];
    root.len == 5 && root.copies == 1
}

pub(super) struct Branches<'a, 'g, T> {
    pub sweep: &'a Sweep<'g, T>,
    pub board: Board,
    pub actor: usize,
    pub reach: [&'a [f64]; 3],
    pub first: usize,
    pub policy: &'a [f64],
    pub stride: usize,
}

impl<T: Storage> Branches<'_, '_, T> {
    pub(super) fn run<P: Play>(
        &self,
        mut rows: P,
        out: &mut [f64],
        work: Scratch<'_>,
    ) -> Result<(), String> {
        let n = self.reach[self.actor].len();
        let count = out.len() / self.stride;
        let nodes = &self.sweep.game.map.blocks[self.first..self.first + count];
        let groups = work.scans.len();
        debug_assert!(groups >= 1);

        if groups == 1 || count == 1 {
            let sweep = Sweep {
                // This sub-sweep stays inside the original pool. The
                // group count controls further splits, never pool size.
                workers: groups,
                ..*self.sweep
            };
            let (next, values) = work.values.split_at_mut(n);
            for (a, result) in out.chunks_exact_mut(self.stride).enumerate() {
                let (sub, tail) = rows.split(nodes[a].span);
                rows = tail;
                let policy = &self.policy[a * n..][..n];
                for j in 0..n {
                    next[j] = self.reach[self.actor][j] * policy[j];
                }
                let mut reach = self.reach;
                reach[self.actor] = next;
                sweep.visit(
                    self.first + a,
                    self.board,
                    reach,
                    sub,
                    result,
                    Scratch {
                        values,
                        scans: work.scans,
                    },
                )?;
            }
            return Ok(());
        }

        // The check branch can contain many more decisions than a shove.
        // Weight by strategy cells plus one hand range for the leaf itself.
        let leaf = self.sweep.total / 3;
        let total = nodes.iter().map(|b| b.span + leaf).sum::<usize>();
        let mut cells = nodes[0].span;
        let mut cut = 1;
        while cut + 1 < count {
            let current = cells + cut * leaf;
            let next = current + nodes[cut].span + leaf;
            if (2 * next).abs_diff(total) >= (2 * current).abs_diff(total) {
                break;
            }
            cells += nodes[cut].span;
            cut += 1;
        }
        let left = (((cells + cut * leaf) * groups + total / 2) / total).clamp(1, groups - 1);
        let (a, b) = rows.split(cells);
        let (lo, hi) = out.split_at_mut(self.stride * cut);
        let (p, q) = work.values.split_at_mut(work.values.len() / groups * left);
        let (xs, ys) = work.scans.split_at_mut(left);
        let (first, second) = self.policy.split_at(n * cut);
        let (l, r) = rayon::join(
            || {
                Self {
                    policy: first,
                    ..*self
                }
                .run(
                    a,
                    lo,
                    Scratch {
                        values: p,
                        scans: xs,
                    },
                )
            },
            || {
                Self {
                    first: self.first + cut,
                    policy: second,
                    ..*self
                }
                .run(
                    b,
                    hi,
                    Scratch {
                        values: q,
                        scans: ys,
                    },
                )
            },
        );
        l.and(r)
    }
}
