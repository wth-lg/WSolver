use super::{Clock, Trainer};
use crate::{
    equity::{
        river::Terminal,
        runouts::{Index, Runouts},
    },
    postflop::{
        Node, NodeKind,
        update::{self, Discount},
    },
};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy)]
pub(super) enum Pass {
    Train(Discount),
    Profile,
    Best,
}

// Only the longest live path needs storage. A decision keeps policy,
// child values and one reach column, or all opponent reaches and one value.
pub(super) fn workspace(nodes: &[Node], id: usize, widths: [usize; 2]) -> usize {
    let n = widths[0].max(widths[1]);
    match &nodes[id].kind {
        NodeKind::Decision {
            actions, own_cells, ..
        } => {
            let local = if *own_cells == 0 {
                0
            } else {
                2 * own_cells + n
            };
            local
                + actions
                    .iter()
                    .map(|a| workspace(nodes, a.child, widths))
                    .max()
                    .unwrap()
        }
        NodeKind::Chance { child, .. } => {
            widths[0] + widths[1] + n + workspace(nodes, *child, widths)
        }
        _ => 0,
    }
}

struct Cells<'a> {
    regret: &'a mut [f32],
    sum: &'a mut [f32],
}

impl Cells<'_> {
    fn split(self, len: usize) -> (Self, Self) {
        let (r, regret) = self.regret.split_at_mut(len);
        let (s, sum) = self.sum.split_at_mut(len);
        (Self { regret: r, sum: s }, Self { regret, sum })
    }
}

struct Walk<'a> {
    hero: usize,
    pass: Pass,
    nodes: &'a [Node],
    runouts: &'a Runouts,
    pot: f32,
    clock: &'a Clock,
    cancel: &'a AtomicBool,
    visits: usize,
}

impl Trainer {
    pub(super) fn pass(
        &mut self,
        hero: usize,
        pass: Pass,
        cancel: &AtomicBool,
    ) -> Result<(f64, f64), &'static str> {
        let mut walk = Walk {
            hero,
            pass,
            nodes: self.layout.nodes(),
            runouts: &self.runouts,
            pot: self.layout.tree().spot().pot,
            clock: &self.clock,
            cancel,
            visits: 0,
        };
        let reach = self.initial.each_ref().map(Vec::as_slice);
        let (out, work) = self.scratch.split_at_mut(reach[hero].len());
        let cells = Cells {
            regret: &mut self.regrets,
            sum: &mut self.sums,
        };
        let gain = walk.visit(0, Runouts::ROOT, reach, cells, out, work)?;
        let total = reach[hero]
            .iter()
            .zip(out)
            .map(|(&w, v)| f64::from(w) * f64::from(*v))
            .sum::<f64>();
        Ok((total / self.mass, gain / self.mass))
    }
}

impl Walk<'_> {
    // out is a counterfactual value per hero hand. The scalar return is
    // the reach-weighted sum of local deviation gains in a best-response pass.
    fn visit(
        &mut self,
        id: usize,
        board: Index,
        reach: [&[f32]; 2],
        mut cells: Cells<'_>,
        out: &mut [f32],
        work: &mut [f32],
    ) -> Result<f64, &'static str> {
        if self.visits.is_multiple_of(256) {
            self.clock.check(self.cancel)?;
        }
        self.visits += 1;
        let hero = self.hero;
        let n = out.len();
        let mut gain = 0.;
        let kind = &self.nodes[id].kind;
        match kind {
            NodeKind::Fold { total, .. } | NodeKind::Showdown { total } => {
                let mut terminal = Terminal::new(self.pot, *total);
                if let NodeKind::Fold { folder, .. } = kind {
                    terminal.folder = Some(*folder);
                }
                self.runouts
                    .board(board)
                    .values(hero, reach[1 - hero], terminal, out)?;
            }
            NodeKind::Chance {
                denominator,
                child,
                stride,
                ..
            } => {
                let (oop, rest) = work.split_at_mut(reach[0].len());
                let (ip, rest) = rest.split_at_mut(reach[1].len());
                let (value, scratch) = rest.split_at_mut(n);
                out.fill(0.);
                for edge in self.runouts.children(board) {
                    for (seat, row) in [&mut *oop, &mut *ip].into_iter().enumerate() {
                        row.copy_from_slice(reach[seat]);
                        for &blocked in self.runouts.blocked(seat, edge.card) {
                            row[blocked as usize] = 0.;
                        }
                    }
                    // Called all-ins have zero stride but still need every card.
                    let (branch, tail) = cells.split(*stride);
                    cells = tail;
                    gain += self.visit(*child, edge.index, [oop, ip], branch, value, scratch)?;
                    for i in 0..n {
                        out[i] += value[i];
                    }
                }
                for v in out {
                    *v /= *denominator as f32;
                }
                gain /= *denominator as f64;
            }
            NodeKind::Decision {
                player,
                actions,
                own_cells,
            } => {
                if *own_cells == 0 {
                    return self.visit(actions[0].child, board, reach, cells, out, work);
                }
                let (own, mut children) = cells.split(*own_cells);
                let source = match self.pass {
                    Pass::Train(_) => &*own.regret,
                    _ => &*own.sum,
                };
                let (policy, rest) = work.split_at_mut(*own_cells);
                if *player != hero {
                    // The opponent's probability enters terminal values through
                    // reach. Sum the children without weighting a second time.
                    update::policy_reach(source, reach[*player], policy);
                    let (value, scratch) = rest.split_at_mut(n);
                    out.fill(0.);
                    for (action, row) in actions
                        .iter()
                        .zip(policy.chunks_exact(reach[*player].len()))
                    {
                        let (branch, tail) = children.split(self.nodes[action.child].cells);
                        children = tail;
                        let mut next = reach;
                        next[*player] = row;
                        gain += self.visit(action.child, board, next, branch, value, scratch)?;
                        for i in 0..n {
                            out[i] += value[i];
                        }
                    }
                    return Ok(gain);
                }

                update::policy(n, source, policy);
                let (values, rest) = rest.split_at_mut(*own_cells);
                let (row, scratch) = rest.split_at_mut(n);
                for (column, action) in actions.iter().enumerate() {
                    let (branch, tail) = children.split(self.nodes[action.child].cells);
                    children = tail;
                    let span = column * n..(column + 1) * n;
                    update::reach(reach[hero], &policy[span.clone()], row);
                    let mut next = reach;
                    next[hero] = row;
                    gain += self.visit(
                        action.child,
                        board,
                        next,
                        branch,
                        &mut values[span],
                        scratch,
                    )?;
                }
                match self.pass {
                    Pass::Train(d) => {
                        d.update(own.regret, own.sum, reach[hero], policy, values, out)
                    }
                    Pass::Profile => update::mix(policy, values, out),
                    Pass::Best => {
                        out.fill(f32::NEG_INFINITY);
                        for q in values.chunks_exact(n) {
                            for i in 0..n {
                                out[i] = out[i].max(q[i]);
                            }
                        }
                        // Local losses against best continuations telescope to
                        // BR minus profile EV without subtracting two large EVs.
                        for (p, q) in policy.chunks_exact(n).zip(values.chunks_exact(n)) {
                            for i in 0..n {
                                gain += f64::from(reach[hero][i])
                                    * f64::from(p[i])
                                    * (f64::from(out[i]) - f64::from(q[i]));
                            }
                        }
                    }
                }
            }
        }
        Ok(gain)
    }
}
