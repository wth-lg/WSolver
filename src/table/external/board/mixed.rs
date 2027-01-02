//! Change the board while holding the public decision fixed.
//! Betting choices here depend on stacks and payments alone.

use super::{Action, Board, Card, Config, Progress, Question, train_at};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlopDrill {
    pub set: u32,
    pub index: usize,
    pub config: Config,
    /// Draws per pricing block when more than two seats were dealt in.
    pub draws: u32,
}

#[derive(Debug, PartialEq)]
pub struct Mixed {
    pub cards: [[Card; 3]; 5],
    pub questions: [Question; 5],
    pub actions: Vec<Action>,
    /// Absolute starts for training, selection and both scoring blocks.
    /// With exhaustive pricing only training has a proposal start.
    pub starts: [[u64; 4]; 5],
}

impl FlopDrill {
    /// The template supplies the public tree and preflop ranges.
    /// Its board cards play no part in dealing or pricing a hand.
    /// Report a zero-based hand and the training progress on that hand.
    pub fn run(
        &self,
        template: &Board,
        stop: &AtomicBool,
        report: impl FnMut(usize, Progress),
    ) -> Result<Option<Mixed>, String> {
        self.stream(template, stop, report, |_, _, _| {})
    }

    /// Deliver questions in order after pricing, before training
    /// the next flop. If canceled, completed questions remain usable,
    /// but there is no full set to summarize.
    pub fn stream(
        &self,
        template: &Board,
        stop: &AtomicBool,
        mut report: impl FnMut(usize, Progress),
        mut ready: impl FnMut(usize, [Card; 3], &Question),
    ) -> Result<Option<Mixed>, String> {
        if template.cards().len() != 3 {
            return Err("Choose a flop decision for mixed practice.".into());
        }
        let node = template
            .tree()
            .node(self.index)
            .filter(|n| n.actor().is_some())
            .ok_or("Choose a move before betting ends.")?;
        if !(256..=8192).contains(&self.draws) {
            return Err("Use 256 through 8192 draws per practice check.".into());
        }
        let actions = node.choices().map(|(a, _)| a).collect();
        let plan = template.plan(self.config)?;
        // Keep five disjoint intervals above the default study. Each
        // accommodates even 100000 batches of 5 pairs by 256 draws.
        // Once a lane fills, later sets reuse its random numbers on
        // different boards. No pooling across questions or sets.
        const WIDTH: u64 = 1 << 28;
        let span = plan.end() - plan.start() + 524_288 + 32_768;
        let capacity = WIDTH / span;
        if capacity == 0 {
            return Err("Reduce training for this practice set.".into());
        }
        let base = (1 << 29) + u64::from(self.set) % capacity * span;
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let cards = template.line().flops()?.deal(self.set)?;
        let mut starts = [[0; 4]; 5];
        let mut questions = Vec::with_capacity(5);
        for (i, &flop) in cards.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let board = template.line().flop(
                flop,
                template.sizes().flop.clone(),
                template.tree().node_count(),
            )?;
            report(i, Progress::default());
            let offset = base + i as u64 * WIDTH;
            let Some(fit) = train_at(Arc::new(board), self.config, offset, stop, |p| report(i, p))?
            else {
                return Ok(None);
            };
            let item = if template.line().game().stacks.len() == 2 {
                let Some(prices) = fit.price_all(self.index, stop)? else {
                    return Ok(None);
                };
                let seed = template.line().stream().0
                    ^ (fit.plan().end() + 524_288)
                    ^ (self.index as u64).rotate_left(32);
                prices.full_exercise::<1>(seed, |_| true)?
            } else {
                let Some(selected) = fit.practice_one(self.index, 0, self.draws, stop)? else {
                    return Ok(None);
                };
                selected
            };
            let [a, b, c] = item.starts;
            starts[i] = [fit.plan().start(), a, b, c];
            let [q] = item.questions;
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            ready(i, flop, &q);
            questions.push(q);
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let questions = questions
            .try_into()
            .map_err(|_| "Not all five questions were priced.")?;
        Ok(Some(Mixed {
            cards,
            questions,
            actions,
            starts,
        }))
    }
}
