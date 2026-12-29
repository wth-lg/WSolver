mod total;
use super::{
    Clock, Payoff, Rake, Tables, Trainer,
    continuation::Probe,
    forced::settlement,
    frequency::Constraint,
    report::{self, Output},
};
use crate::{
    equity::{
        river::Terminal,
        runouts::{Child, Index, Runouts},
    },
    postflop::{
        Node, NodeKind,
        locks::Fixed,
        sharing::{Cursor, Edge, Plan},
        update::{self, Discount, Prediction},
    },
};
use std::sync::atomic::AtomicBool;
use total::Total;

#[derive(Clone, Copy)]
pub(super) enum Pass {
    Train(Discount),
    Predict(Prediction),
    Wop(update::wop::Round),
    Profile,
    Best,
}

impl Pass {
    // Weight of the previous strategy sum and the current play.
    fn average(self) -> Option<(f32, f32)> {
        match self {
            Self::Train(d) => Some((d.average, 1.)),
            Self::Predict(d) => Some((d.average, 1.)),
            Self::Wop(d) => Some((1., d.weight.unwrap_or(0.))),
            Self::Profile | Self::Best => None,
        }
    }
}

// Reserve the longest live path. A parallel chance keeps one value per
// physical card and one shorter path per independent task.
pub(super) fn workspace(
    nodes: &[Node],
    id: usize,
    widths: [usize; 2],
    threads: usize,
    parallel: &mut bool,
) -> usize {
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
                    .map(|a| workspace(nodes, a.child, widths, threads, parallel))
                    .max()
                    .unwrap()
        }
        NodeKind::Chance {
            child,
            fanout,
            stride,
            ..
        } => {
            let rows = widths[0] + widths[1];

            let lane = rows + workspace(nodes, *child, widths, 1, parallel);
            if should_split(threads, *fanout, *stride, rows) {
                *parallel = true;
                tasks(threads, *fanout) * lane + fanout * n
            } else {
                lane + n
            }
        }
        _ => 0,
    }
}

pub(super) const MAX_CARDS: usize = 49;

// Every turn from a flop has another full street of river cards. For a
// river deal alone, use starting reach rows plus learned cells as a work
// estimate. Below roughly 1,500 per worker the join cost can dominate.
pub(super) fn should_split(threads: usize, fanout: usize, stride: usize, rows: usize) -> bool {
    threads > 1 && (fanout == MAX_CARDS || fanout * (stride + rows) >= 1_500 * threads)
}

// Leave spare tasks for work stealing on mixed-speed cores.
fn tasks(threads: usize, fanout: usize) -> usize {
    (threads * 3).min(fanout)
}

// Decision and reach workspace, plus locked chance sums for this task.
type Scratch<'a> = (&'a mut [f32], &'a mut [f64]);

// Only the outer chance can fork. A flop needs a river accumulator
// per task in addition to its own turn accumulator.
pub(super) fn chance_rows(board: usize, threads: usize) -> usize {
    match board {
        3 if threads > 1 => 1 + tasks(threads, MAX_CARDS),
        3 => 2,
        4 => 1,
        _ => 0,
    }
}

struct Cells<'a> {
    regret: &'a mut [f32],
    sum: &'a mut [f32],
    prediction: Option<&'a mut [f32]>,
}

impl Cells<'_> {
    // Every pass visits cells in layout order, even at zero reach.
    // Take a decision's own rows here. Only parallel jobs need subtree spans.
    fn take(&mut self, len: usize) -> Self {
        Self {
            regret: self.regret.split_off_mut(..len).unwrap(),
            sum: self.sum.split_off_mut(..len).unwrap(),
            prediction: self
                .prediction
                .as_mut()
                .map(|p| p.split_off_mut(..len).unwrap()),
        }
    }
}

enum Capture<'a> {
    Street(report::Capture<'a>),
    Profile(&'a mut Probe, &'a super::Layout, f64),
    Best(&'a mut Probe),
}

impl Capture<'_> {
    fn record(
        &mut self,
        id: usize,
        reach: [&[f32]; 2],
        policy: &[f32],
        values: &[f32],
        best: &[f32],
        board: &super::Board,
    ) -> Result<(), &'static str> {
        match self {
            Self::Street(c) => c.record(id, reach, policy, values, board),
            Self::Profile(p, layout, mass) if p.node == id => {
                p.profile(layout, *mass, reach, policy, values)?;
                if !best.is_empty() {
                    p.best(best)?;
                }
                Ok(())
            }
            Self::Best(p) if p.node == id => p.best(values),
            _ => Ok(()),
        }
    }
}

struct Walk<'a, const SHARED: bool, const CASH: bool, const PRIZE: bool, const PAIRED: bool> {
    threads: usize,
    hero: usize,
    pass: Pass,
    nodes: &'a [Node],
    locks: &'a [Fixed],
    cursor: Option<Cursor<'a>>,
    runouts: &'a Tables,
    prices: &'a [[Payoff; 2]],
    pot: f32,
    rake: Rake,
    clock: &'a Clock,
    cancel: &'a AtomicBool,
    visits: usize,
    capture: Option<Capture<'a>>,
    frequency: Option<&'a mut Constraint>,
}

pub(super) struct PassResult {
    pub(super) value: f64,
    // Deviation gain when evaluating a best response, otherwise the profile fee.
    pub(super) weighted: f64,
    pub(super) paired_best: Option<f64>,
}

impl Trainer {
    pub(super) fn pass(
        &mut self,
        hero: usize,
        pass: Pass,
        cancel: &AtomicBool,
        reports: Option<&mut Output<'_>>,
    ) -> Result<PassResult, &'static str> {
        // Specialize once per pass. Keep cursor lookups and terminal
        // pricing out of the ordinary physical traversal.
        let pair = self.paired && matches!(pass, Pass::Profile);
        let traverse = match (
            self.sharing.is_some(),
            self.rake.enabled(),
            !self.prices.is_empty(),
        ) {
            (false, false, false) if pair => Self::traverse::<false, false, false, true>,
            (true, false, false) if pair => Self::traverse::<true, false, false, true>,
            (false, false, false) => Self::traverse::<false, false, false, false>,
            (false, true, false) => Self::traverse::<false, true, false, false>,
            (true, false, false) => Self::traverse::<true, false, false, false>,
            (true, true, false) => Self::traverse::<true, true, false, false>,
            (false, false, true) => Self::traverse::<false, false, true, false>,
            (true, false, true) => Self::traverse::<true, false, true, false>,
            (_, true, true) => unreachable!("tournament prizes exclude rake"),
        };
        traverse(self, hero, pass, cancel, reports)
    }

    fn traverse<const SHARED: bool, const CASH: bool, const PRIZE: bool, const PAIRED: bool>(
        &mut self,
        hero: usize,
        pass: Pass,
        cancel: &AtomicBool,
        reports: Option<&mut Output<'_>>,
    ) -> Result<PassResult, &'static str> {
        let mut walk = Walk::<SHARED, CASH, PRIZE, PAIRED> {
            threads: self.layout.tree().spot().threads,
            hero,
            pass,
            nodes: self.layout.nodes(),
            locks: &self.layout.locks,
            cursor: self.sharing.as_ref().map(Plan::root),
            runouts: &self.runouts,
            prices: &self.prices,
            pot: self.layout.tree().spot().pot,
            rake: self.rake,
            clock: &self.clock,
            cancel,
            visits: 0,
            frequency: self.frequency.as_mut(),
            capture: match (reports, pass) {
                (Some(Output::Street(reports)), Pass::Profile) => {
                    Some(Capture::Street(report::Capture {
                        reports,
                        ids: self.layout.starting_nodes(),
                        initial: &self.initial,
                    }))
                }
                (Some(Output::Hand(p)), Pass::Profile) if p.player == hero => {
                    Some(Capture::Profile(p, &self.layout, self.mass))
                }
                (Some(Output::Hand(p)), Pass::Best) if p.player == hero => Some(Capture::Best(p)),
                _ => None,
            },
        };
        let reach = self.initial.each_ref().map(Vec::as_slice);
        let (out, work) = self
            .scratch
            .split_at_mut(width::<PAIRED>(reach[hero].len()));
        let mut cells = Cells {
            regret: &mut self.regrets,
            sum: &mut self.sums,
            prediction: self.prediction.as_deref_mut(),
        };
        let weighted = walk.visit(
            0,
            Runouts::ROOT,
            reach,
            &mut cells,
            out,
            (work, &mut self.chance_sums),
        )?;
        let (value, best) = out.split_at(reach[hero].len());
        Ok(PassResult {
            value: dot(reach[hero], value) / self.mass,
            weighted: weighted / self.mass,
            paired_best: PAIRED.then(|| dot(reach[hero], best) / self.mass),
        })
    }
}

// A paired row holds profile first, then best response for the same hands.
fn width<const PAIRED: bool>(hands: usize) -> usize {
    if PAIRED { 2 * hands } else { hands }
}

fn dot(reach: &[f32], values: &[f32]) -> f64 {
    reach
        .iter()
        .zip(values)
        .map(|(&w, &v)| f64::from(w) * f64::from(v))
        .sum()
}

impl<'a, const SHARED: bool, const CASH: bool, const PRIZE: bool, const PAIRED: bool>
    Walk<'a, SHARED, CASH, PRIZE, PAIRED>
{
    fn frame(&self) -> Option<Cursor<'a>> {
        if SHARED { self.cursor } else { None }
    }

    fn cells(&self, id: usize) -> usize {
        self.frame().map_or(self.nodes[id].cells, |c| c.cells(id))
    }

    // Only the OOP profile pass counts fees. Use the output row as scratch
    // before pricing the player. Both reaches already include their actions.
    #[inline]
    fn terminal(
        &self,
        board: Index,
        reach: [&[f32]; 2],
        total: [f32; 2],
        out: &mut [f32],
    ) -> Result<(Terminal, f64), &'static str> {
        let mut terminal = Terminal::new(self.pot, total);
        if !CASH {
            return Ok((terminal, 0.));
        }
        terminal.deduction = self.rake.deduction(self.pot, total);
        let mut fee = 0.;
        if terminal.deduction > 0. && self.hero == 0 && matches!(self.pass, Pass::Profile) {
            self.runouts.board(board).compatible(0, reach[1], out)?;
            fee = dot(reach[0], out) * f64::from(terminal.deduction);
        }
        Ok((terminal, fee))
    }

    #[inline]
    fn poll(&mut self) -> Result<(), &'static str> {
        if self.visits.is_multiple_of(256) {
            self.clock.check(self.cancel)?;
        }
        self.visits += 1;
        Ok(())
    }

    // Each output lane holds a counterfactual value per hero hand.
    // The scalar carries deviation gains on Best and paired chips,
    // or house fees on a standalone Profile.
    // Both need the same chance normalization and orbit multiplicities.
    // Resolve leaves here so only decisions and deals enter a recursive frame.
    #[inline(always)]
    fn visit(
        &mut self,
        id: usize,
        board: Index,
        reach: [&[f32]; 2],
        cells: &mut Cells<'_>,
        out: &mut [f32],
        work: Scratch<'_>,
    ) -> Result<f64, &'static str> {
        self.poll()?;
        let hero = self.hero;
        let kind = &self.nodes[id].kind;
        match kind {
            NodeKind::Fold { total, .. } | NodeKind::Showdown { total } => {
                if PRIZE {
                    self.runouts.board(board).priced(
                        hero,
                        reach[1 - hero],
                        self.prices[id][hero],
                        out,
                    )?;
                    return Ok(0.);
                }
                let (mut terminal, fee) = self.terminal(board, reach, *total, out)?;
                if let NodeKind::Fold { folder, .. } = kind {
                    terminal.folder = Some(*folder);
                }
                let board = self.runouts.board(board);
                if PAIRED {
                    let (profile, best) = out.split_at_mut(reach[hero].len());
                    board.values(hero, reach[1 - hero], terminal, profile)?;
                    best.copy_from_slice(profile);
                } else {
                    board.values(hero, reach[1 - hero], terminal, out)?;
                }
                Ok(fee)
            }
            _ => self.branch(id, board, reach, cells, out, work),
        }
    }

    fn branch(
        &mut self,
        id: usize,
        board: Index,
        reach: [&[f32]; 2],
        cells: &mut Cells<'_>,
        out: &mut [f32],
        (work, sums): Scratch<'_>,
    ) -> Result<f64, &'static str> {
        let hero = self.hero;
        let n = out.len();
        let mut gain = 0.;
        match &self.nodes[id].kind {
            NodeKind::Fold { .. } | NodeKind::Showdown { .. } => unreachable!(),
            NodeKind::Chance {
                denominator,
                child,
                stride,
                ..
            } => {
                let edges = match self.runouts {
                    Tables::Full(all) => all.children(board),
                    Tables::Forced(table) => {
                        let total = settlement(self.nodes, id).expect("validated forced showdown");
                        let (terminal, fee) = self.terminal(board, reach, total, out)?;
                        table.values(hero, reach[1 - hero], terminal, out)?;
                        return Ok(fee);
                    }
                };

                let (mut total, sums) = Total::new(out, sums);
                if should_split(
                    self.threads,
                    edges.len(),
                    *stride,
                    reach[0].len() + reach[1].len(),
                ) {
                    let branch = cells.take(self.cells(id));
                    gain = self.parallel(id, edges, reach, branch, &mut total, (work, sums))?;
                } else if let Some(parent) = self.frame() {
                    let (value, scratch) = work.split_at_mut(n);
                    for edge in parent.edges(id) {
                        self.cursor = edge.next.shared_rivers();
                        let g = self.deal(
                            *child,
                            &edges[edge.ordinal],
                            reach,
                            cells,
                            value,
                            (scratch, sums),
                        )?;
                        gain += total.restore(parent, hero, &edge, value) as f64 * g;
                    }
                    self.cursor = Some(parent);
                } else {
                    let (value, scratch) = work.split_at_mut(n);
                    for edge in edges {
                        gain += self.deal(*child, edge, reach, cells, value, (scratch, sums))?;
                        total.add(value);
                    }
                }
                total.finish(*denominator);
                gain /= *denominator as f64;
            }
            NodeKind::Decision {
                player,
                actions,
                own_cells,
            } => {
                if *own_cells == 0 {
                    let gain =
                        self.visit(actions[0].child, board, reach, cells, out, (work, sums))?;
                    if *player == hero
                        && board == Runouts::ROOT
                        && let Some(c) = &mut self.capture
                    {
                        let (value, best) = out.split_at(reach[hero].len());
                        c.record(id, reach, &[], value, best, self.runouts.board(board))?;
                    }
                    return Ok(gain);
                }
                let fixed = if board == Runouts::ROOT && !self.locks.is_empty() {
                    Fixed::at(self.locks, id)
                } else {
                    None
                };
                // Only the root can consume the range-wide constraint.
                let mut target = if id == 0 { self.frequency.take() } else { None };
                let own = cells.take(*own_cells);
                let source = match self.pass {
                    Pass::Train(_) => &*own.regret,
                    Pass::Predict(_) | Pass::Wop(_) => own.prediction.as_deref().unwrap(),
                    _ => &*own.sum,
                };
                let (policy, rest) = work.split_at_mut(*own_cells);
                if *player != hero {
                    // The opponent's probability enters terminal values through
                    // reach. Sum the children without weighting a second time.
                    if let Some(t) = target {
                        let parent = reach[*player];
                        t.policy(self.pass, parent.len(), source, policy)?;
                        for column in policy.chunks_exact_mut(parent.len()) {
                            for (p, r) in column.iter_mut().zip(parent) {
                                *p *= r;
                            }
                        }
                    } else {
                        update::policy_reach(source, reach[*player], policy);
                    }
                    if let Some(lock) = fixed {
                        lock.apply(policy, reach[*player], true)?;
                    }
                    let (value, scratch) = rest.split_at_mut(n);
                    // Write the first child's result directly to the accumulator.
                    // Remaining actions add in the same order, including paired lanes.
                    for (index, (action, row)) in actions
                        .iter()
                        .zip(policy.chunks_exact(reach[*player].len()))
                        .enumerate()
                    {
                        let mut next = reach;
                        next[*player] = row;
                        let target = if index == 0 { &mut *out } else { &mut *value };
                        gain +=
                            self.visit(action.child, board, next, cells, target, (scratch, sums))?;
                        if index > 0 {
                            for i in 0..n {
                                out[i] += value[i];
                            }
                        }
                    }
                    return Ok(gain);
                }

                let n = reach[hero].len();
                if let Some(t) = &mut target {
                    t.policy(self.pass, n, source, policy)?;
                } else {
                    update::policy(n, source, policy);
                }
                if let Some(lock) = fixed {
                    lock.apply(policy, reach[hero], false)?;
                }
                let (values, rest) = rest.split_at_mut(*own_cells);
                let (best, rest) = rest.split_at_mut(if PAIRED { *own_cells } else { 0 });
                let (row, scratch) = rest.split_at_mut(n);
                // Counterfactual values depend only on the opponent reach.
                // If the first two actions are terminal fold and call, both
                // use this exact board and the same opponent distribution.
                let mut done = 0;
                if !CASH
                    && !PRIZE
                    && let [f, c, ..] = &actions[..]
                    && let NodeKind::Fold { folder, total } = self.nodes[f.child].kind
                    && folder == hero
                    && let NodeKind::Showdown { total: paid } = self.nodes[c.child].kind
                {
                    self.poll()?;
                    self.poll()?;
                    let mut fold = Terminal::new(self.pot, total);
                    fold.folder = Some(hero);
                    self.runouts.board(board).fold_call(
                        hero,
                        reach[1 - hero],
                        fold,
                        Terminal::new(self.pot, paid),
                        &mut values[..2 * n],
                    )?;
                    if PAIRED {
                        best[..2 * n].copy_from_slice(&values[..2 * n]);
                    }
                    done = 2;
                }
                for (column, action) in actions.iter().enumerate().skip(done) {
                    let span = column * n..(column + 1) * n;
                    let mut next = reach;
                    // Without further choices there's no downstream average
                    // or gain to weight. Profile still needs reach for reports and rake.
                    if self.nodes[action.child].cells != 0 || matches!(self.pass, Pass::Profile) {
                        update::reach(reach[hero], &policy[span.clone()], row);
                        next[hero] = row;
                    }
                    if PAIRED {
                        // The parent output is free until backup. Keep contiguous
                        // action columns for the same capture and mix kernels.
                        gain +=
                            self.visit(action.child, board, next, cells, out, (scratch, sums))?;
                        values[span.clone()].copy_from_slice(&out[..n]);
                        best[span].copy_from_slice(&out[n..]);
                    } else {
                        gain += self.visit(
                            action.child,
                            board,
                            next,
                            cells,
                            &mut values[span],
                            (scratch, sums),
                        )?;
                    }
                }
                // Keep the columns before either the profile mix or the best-response max.
                if board == Runouts::ROOT
                    && let Some(c) = &mut self.capture
                {
                    c.record(id, reach, policy, values, best, self.runouts.board(board))?;
                }
                let (backup, values, out) = if PAIRED {
                    let (profile, response) = out.split_at_mut(n);
                    update::mix(policy, values, profile);
                    (Pass::Best, best, response)
                } else {
                    (self.pass, values, out)
                };
                if let Some(t) = target {
                    // The coupled learner already provides a feasible next
                    // strategy. Only accumulate its actual play at this node.
                    if let Constraint::Mirror(m) = t
                        && let Some((keep, weight)) = backup.average()
                    {
                        update::mix(policy, values, out);
                        m.observe(values)?;
                        for (s, p) in own.sum.chunks_exact_mut(n).zip(policy.chunks_exact(n)) {
                            for i in 0..n {
                                s[i] = keep * s[i] + weight * reach[hero][i] * p[i];
                            }
                        }
                        return Ok(gain);
                    }
                    match backup {
                        Pass::Best => {
                            // A profitable deviation on one row may require a
                            // sacrifice elsewhere. Only the total is nonnegative.
                            t.best_response(values, out)?;
                            let mut local = 0.;
                            for (p, q) in policy.chunks_exact(n).zip(values.chunks_exact(n)) {
                                for i in 0..n {
                                    local += f64::from(reach[hero][i])
                                        * f64::from(p[i])
                                        * (f64::from(out[i]) - f64::from(q[i]));
                                }
                            }
                            return Ok(gain + local.max(0.));
                        }
                        Pass::Train(_) | Pass::Predict(_) => {
                            let Constraint::Regret(t) = t else {
                                unreachable!()
                            };
                            t.adjust(policy, values, reach[hero])?;
                            // Keep the kernel's discount but accumulate the
                            // projected policy instead of the recommendation.
                            row.fill(0.);
                            match backup {
                                Pass::Train(d) => {
                                    d.update(own.regret, own.sum, row, &t.raw, values, out)
                                }
                                Pass::Predict(d) => d.update(
                                    [own.regret, own.prediction.unwrap(), own.sum],
                                    row,
                                    &t.raw,
                                    values,
                                    out,
                                ),
                                _ => unreachable!(),
                            }
                            for (s, p) in own.sum.chunks_exact_mut(n).zip(policy.chunks_exact(n)) {
                                for i in 0..n {
                                    s[i] += reach[hero][i] * p[i];
                                }
                            }
                            return Ok(gain);
                        }
                        Pass::Profile => {}
                        Pass::Wop(d) => {
                            let Constraint::Regret(t) = t else {
                                unreachable!()
                            };
                            t.adjust(policy, values, reach[hero])?;
                            d.update_with_average(
                                [own.regret, own.prediction.unwrap(), own.sum],
                                reach[hero],
                                &t.raw,
                                policy,
                                values,
                                out,
                            );
                            return Ok(gain);
                        }
                    }
                }
                match backup {
                    Pass::Train(d) => {
                        d.update(own.regret, own.sum, reach[hero], policy, values, out)
                    }
                    Pass::Predict(d) => d.update(
                        [own.regret, own.prediction.unwrap(), own.sum],
                        reach[hero],
                        policy,
                        values,
                        out,
                    ),
                    Pass::Wop(d) => d.update(
                        [own.regret, own.prediction.unwrap(), own.sum],
                        reach[hero],
                        policy,
                        values,
                        out,
                    ),
                    Pass::Profile => update::mix(policy, values, out),
                    Pass::Best => {
                        out.fill(f32::NEG_INFINITY);
                        for q in values.chunks_exact(n) {
                            for i in 0..n {
                                out[i] = out[i].max(q[i]);
                            }
                        }
                        // Fixed hands mix best continuations at their prescribed
                        // frequencies. Only descendants can contribute a gain.
                        if let Some(lock) = fixed {
                            update::mix(policy, values, row);
                            for i in 0..n {
                                if lock.covers(i) {
                                    out[i] = row[i];
                                }
                            }
                        }
                        // Local losses against best continuations telescope to
                        // BR minus profile EV without subtracting two large EVs.
                        for (p, q) in policy.chunks_exact(n).zip(values.chunks_exact(n)) {
                            for i in 0..n {
                                if fixed.is_some_and(|lock| lock.covers(i)) {
                                    continue;
                                }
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

    fn deal(
        &mut self,
        child: usize,
        edge: &Child,
        reach: [&[f32]; 2],
        cells: &mut Cells<'_>,
        value: &mut [f32],
        (work, sums): Scratch<'_>,
    ) -> Result<f64, &'static str> {
        let Tables::Full(all) = self.runouts else {
            unreachable!("only a full traversal deals individual cards");
        };
        let (oop, rest) = work.split_at_mut(reach[0].len());
        let (ip, scratch) = rest.split_at_mut(reach[1].len());
        for (seat, row) in [&mut *oop, &mut *ip].into_iter().enumerate() {
            row.copy_from_slice(reach[seat]);
            for &blocked in all.blocked(seat, edge.card) {
                row[blocked as usize] = 0.;
            }
        }
        self.visit(child, edge.index, [oop, ip], cells, value, (scratch, sums))
    }

    // Only descendants of a chance node can fork. Their values return
    // to the opening street before the report is written.
    fn fork(&self) -> Self {
        Self {
            threads: 1,
            visits: 0,
            capture: None,
            frequency: None,
            ..*self
        }
    }

    #[inline(never)]
    fn parallel(
        &self,
        id: usize,
        edges: &[Child],
        reach: [&[f32]; 2],
        cells: Cells<'_>,
        out: &mut Total<'_>,
        (work, sums): Scratch<'_>,
    ) -> Result<f64, &'static str> {
        let count = self.frame().map_or(edges.len(), |c| c.edges(id).len());
        let mut gains = [0.; MAX_CARDS];
        let gains = &mut gains[..count];
        let (values, scratch) = work.split_at_mut(out.len() * count);
        let batch = Batch {
            first: 0,
            edges,
            values,
            gains,
            cells,
            scratch,
            sums,
        };
        // Only the outer chance splits. Each task polls on its first visit.
        batch.run(self.fork(), id, reach, tasks(self.threads, count))?;
        // Use the same order as the serial path regardless of task boundaries.
        let mut total = 0.;
        let results = values.chunks_exact(out.len()).zip(gains.iter());
        if let Some(parent) = self.frame() {
            for (edge, (row, &gain)) in parent.edges(id).zip(results) {
                total += out.restore(parent, self.hero, &edge, row) as f64 * gain;
            }
            return Ok(total);
        }
        for (row, &gain) in results {
            total += gain;
            out.add(row);
        }
        Ok(total)
    }
}

// Each job gets consecutive cards and exclusive storage. Strategy slices
// may be empty after a called shove, so split by cards, never by cells.
struct Batch<'a> {
    first: usize,
    edges: &'a [Child],
    values: &'a mut [f32],
    gains: &'a mut [f64],
    cells: Cells<'a>,
    scratch: &'a mut [f32],
    sums: &'a mut [f64],
}

impl Batch<'_> {
    fn run<const SHARED: bool, const CASH: bool, const PRIZE: bool, const PAIRED: bool>(
        mut self,
        mut walk: Walk<'_, SHARED, CASH, PRIZE, PAIRED>,
        id: usize,
        reach: [&[f32]; 2],
        jobs: usize,
    ) -> Result<(), &'static str> {
        let n = width::<PAIRED>(reach[walk.hero].len());
        let NodeKind::Chance { child, stride, .. } = walk.nodes[id].kind else {
            unreachable!()
        };
        let parent = walk.frame();
        if jobs == 1 {
            let mut reps = parent.map(|c| c.edges(id).skip(self.first));
            for (i, (value, gain)) in self.values.chunks_exact_mut(n).zip(self.gains).enumerate() {
                let ordinal = if let Some(reps) = &mut reps {
                    let edge = reps.next().unwrap();
                    walk.cursor = edge.next.shared_rivers();
                    edge.ordinal
                } else {
                    self.first + i
                };
                *gain = walk.deal(
                    child,
                    &self.edges[ordinal],
                    reach,
                    &mut self.cells,
                    value,
                    (self.scratch, self.sums),
                )?;
            }
            return Ok(());
        }
        let left = jobs / 2;
        let mid = self.gains.len() * left / jobs;
        let (values, more_values) = self.values.split_at_mut(mid * n);
        let (gains, more_gains) = self.gains.split_at_mut(mid);
        // A turn can break a symmetry, changing the number of stored rivers.
        let len = parent.map_or(mid * stride, |c| {
            let start = |index| c.edges(id).nth(index).unwrap().span.start;
            start(self.first + mid) - start(self.first)
        });
        let cells = self.cells.take(len);
        let (scratch, more_scratch) = self.scratch.split_at_mut(self.scratch.len() / jobs * left);
        let (sums, more_sums) = self.sums.split_at_mut(self.sums.len() / jobs * left);
        let first = Self {
            first: self.first,
            edges: self.edges,
            values,
            gains,
            cells,
            scratch,
            sums,
        };
        let second = Self {
            first: self.first + mid,
            edges: self.edges,
            values: more_values,
            gains: more_gains,
            cells: self.cells,
            scratch: more_scratch,
            sums: more_sums,
        };
        let other = walk.fork();
        let (first, second) = rayon::join(
            || first.run(walk, id, reach, left),
            || second.run(other, id, reach, jobs - left),
        );
        first?;
        second
    }
}
