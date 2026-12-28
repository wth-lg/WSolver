use super::*;
use crate::postflop::update::{Regret, Schedule};

/// Admission bounds for the requested rounds and a fresh measurement.
#[derive(Clone, Copy, Debug)]
pub struct TrainQuote {
    /// Candidate deal visits plus policy scans and rank preparation.
    pub work: u64,
    /// Game, current policy, regrets, sums, path, scratch and report.
    /// Includes worker stacks. Excludes allocator and pool overhead,
    /// ranker temporaries and caller frames.
    pub bytes: usize,
}

/// The measured average. Gains describe this profile against two fixed
/// opponents per seat. Multiplayer training need not converge.
pub struct Trained {
    pub profile: Profile,
    pub rounds: u32,
    pub schedule: Schedule,
    pub values: [Values; 3],
}

// Policy rows stay decision-major. Each learned plane groups the same
// cells by seat and private hand, including both blocked river slots.
impl Branch {
    fn index_hands(&mut self, boards: usize, widths: &mut [usize; 3]) {
        match self {
            Self::Decision(d) => {
                // Each width is bounded by the admitted policy's cell count.
                d.column = widths[d.seat] as u32;
                widths[d.seat] += boards * d.actions.len();
                for child in &mut d.children {
                    child.index_hands(boards, widths);
                }
            }
            Self::River(next) => next.index_hands(48, widths),
            Self::End { .. } => {}
        }
    }
}

impl Game {
    /// At most 10,000 rounds and 512 million work units, within the
    /// original memory cap and the single-evaluation limit.
    pub fn training_quote(&self, rounds: u32) -> Result<TrainQuote, String> {
        self.training_quote_with_workers(rounds, 1)
    }

    /// Quote training and final measurement with one to four workers.
    pub fn training_quote_with_workers(
        &self,
        rounds: u32,
        workers: usize,
    ) -> Result<TrainQuote, String> {
        if !(1..=10_000).contains(&rounds) {
            return Err("use 1 to 10000 three-seat rounds".into());
        }
        let pass = self.plan(&self.tree, None, workers)?.quote;
        let q = self.quote;
        // One expanded traversal per round and one measurement. Charge
        // a full policy scan per seat, plus initialization and extraction.
        let n = u64::from(rounds);
        let cells = (q.policy_bytes / size_of::<f64>()) as u64;
        let work = (n + 1) * pass.deal_visits as u64
            + (3 * n + 2) * cells
            + 46 * q.combos.iter().sum::<usize>() as u64;
        const LIMIT: u64 = 512_000_000;
        if work > LIMIT {
            return Err(format!("up to {work} training work units, limit {LIMIT}"));
        }
        // At most five actions per street and a river, rounded up to
        // include spare path capacity. Profile is included in game_bytes.
        let bytes = q.game_bytes
            + 3 * q.policy_bytes
            + pass.workspace_bytes
            + 16 * size_of::<Step>()
            + size_of::<Trained>()
            - size_of::<Profile>();
        if bytes > self.cap {
            return Err(format!("training needs {bytes} bytes, limit {}", self.cap));
        }
        Ok(TrainQuote { work, bytes })
    }

    /// Train for the explicit horizon, independent of the legacy solver's
    /// iteration, time, thread and target settings. Start uniformly.
    /// In rounds t = 1..=rounds, seats 0, 1 and 2 each
    /// play one frozen pass against the latest other seats. The schedule
    /// discounts the previous regrets and average sums once per round.
    ///
    /// Regret increments use both opponents' range and action weights
    /// and physical chance. Own prior weight is constant for the hand
    /// and drops out of regret matching. The average adds the played policy
    /// times only the player's preceding action probabilities. A
    /// zero own prefix contributes zero but still learns. Rows without
    /// positive regret or average mass use the uniform distribution.
    ///
    /// Progress counts complete rounds. After the last callback the
    /// returned average still needs measurement. Cancellation discards it.
    pub fn train(
        self,
        rounds: u32,
        schedule: Schedule,
        cancel: &AtomicBool,
        progress: impl FnMut(u32),
    ) -> Result<Trained, String> {
        self.train_with_workers(rounds, schedule, 1, cancel, progress)
    }

    /// As [Self::train], with one to four private-hand workers. A local
    /// pool serves every seat and the final measurement. Progress runs
    /// on the caller after all three seats have installed their updates.
    pub fn train_with_workers(
        mut self,
        rounds: u32,
        schedule: Schedule,
        workers: usize,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u32),
    ) -> Result<Trained, String> {
        check(cancel)?;
        self.training_quote_with_workers(rounds, workers)?;
        let mut widths = [0; 3];
        self.tree.index_hands(1, &mut widths);
        let mut base = 0;
        let spans = [0, 1, 2].map(|s| {
            let start = base;
            base += widths[s] * self.hands[s].len();
            start..base
        });
        debug_assert_eq!(base, self.quote.policy_bytes / size_of::<f64>());
        let mut profile = self.profile(cancel, |_, p| p.fill(1. / p.len() as f64))?;
        let mut workspace = Workspace::new(&profile.game, workers, cancel)?;
        let zeros = || {
            let mut v = Vec::new();
            v.try_reserve_exact(profile.policy.len())
                .map_err(|_| "cannot allocate three-seat training cells")?;
            v.resize(profile.policy.len(), 0.);
            Ok::<_, String>(v)
        };
        let mut regret = zeros()?;
        let mut sum = zeros()?;
        let mut line = Vec::with_capacity(16);
        for t in 1..=rounds {
            let (discount, average) = schedule.coefficients(t, rounds)?;
            for seat in 0..3 {
                let update = Update {
                    width: widths[seat],
                    regret: &mut regret[spans[seat].clone()],
                    sum: &mut sum[spans[seat].clone()],
                    discount,
                    average,
                };
                workspace.seat(&profile, seat, cancel, Some(update))?;
                profile.install(&regret, &spans, Some(seat), &mut line, cancel)?;
            }
            progress(t);
            check(cancel)?;
        }
        profile.install(&sum, &spans, None, &mut line, cancel)?;
        let values = workspace.measure(&profile, cancel)?;
        Ok(Trained {
            profile,
            rounds,
            schedule,
            values,
        })
    }
}

pub(super) struct Update<'a> {
    width: usize,
    regret: &'a mut [f64],
    sum: &'a mut [f64],
    discount: Regret<f64>,
    average: f64,
}

impl<'a> Update<'a> {
    // Give the next contiguous batch exclusive access to both planes.
    pub(super) fn take(&mut self, hands: usize) -> Self {
        let cells = hands * self.width;
        let (regret, tail) = std::mem::take(&mut self.regret).split_at_mut(cells);
        self.regret = tail;
        let (sum, tail) = std::mem::take(&mut self.sum).split_at_mut(cells);
        self.sum = tail;
        Self {
            regret,
            sum,
            ..*self
        }
    }
    // Each public history appears exactly once for this traversing hand.
    pub(super) fn record(
        &mut self,
        start: usize,
        own: f64,
        row: &[f64],
        actions: &[f64],
        node: f64,
    ) -> Result<(), String> {
        for (i, (&p, &action)) in row.iter().zip(actions).enumerate() {
            let ix = start + i;
            let old = self.regret[ix];
            let diff = action - node;
            self.regret[ix] = match self.discount {
                Regret::Signed { positive, negative } => {
                    old * if old > 0. { positive } else { negative } + diff
                }
                Regret::Clipped(keep) => (old * keep + diff).max(0.),
            };
            self.sum[ix] = self.average * self.sum[ix] + product(own, p)?;
        }
        Ok(())
    }
}

impl Profile {
    // The policy stays immutable until the whole seat's pass completes.
    fn install(
        &mut self,
        source: &[f64],
        spans: &[std::ops::Range<usize>; 3],
        seat: Option<usize>,
        line: &mut Vec<Step>,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let g = &self.game;
        g.visit(&g.tree, None, line, &mut |d, river, _| {
            check(cancel)?;
            if seat.is_some_and(|s| s != d.seat) {
                return Ok(());
            }
            let span = d.rows(g, river);
            let cols = d.actions.len();
            let rows = self.policy[span].chunks_exact_mut(cols);
            let plane = &source[spans[d.seat].clone()];
            let width = plane.len() / g.hands[d.seat].len();
            let column = d.column as usize + d.board_column(g, river);
            for ((row, cells), hand) in rows.zip(plane.chunks_exact(width)).zip(&g.hands[d.seat]) {
                if river.is_some_and(|c| hand.holds(c)) {
                    continue;
                }
                let weights = &cells[column..column + cols];
                let total = weights.iter().map(|x| x.max(0.)).sum::<f64>();
                if total == 0. {
                    row.fill(1. / cols as f64);
                } else {
                    for (p, w) in row.iter_mut().zip(weights) {
                        *p = probability(w.max(0.), total)?;
                    }
                }
            }
            Ok(())
        })
    }
}
