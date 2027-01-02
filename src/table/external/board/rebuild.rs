use super::{BoardStudy, Card, Fit, Profile, Progress, RoundSetup, Street, train};
use crate::table::external::Study;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// The root followed by every chosen action on one street.
/// Only the last street has a decision at the final index.
pub struct Rebuilt {
    pub fit: Arc<Fit>,
    pub path: Vec<usize>,
}

impl BoardStudy {
    /// Record the inputs of a linked line. Supply the original
    /// preflop training schedule and one fit per street in order.
    /// Training uses the usual start of each street's deal stream.
    pub fn capture(
        preflop: Study,
        fits: &[&Fit],
        index: usize,
        example: [Card; 2],
    ) -> Result<Self, String> {
        let study = Self::record(preflop, fits, index, example)?;
        study.validate()?;
        Ok(study)
    }

    /// End at the first turn decision, before training either later street.
    /// Supply the final flop index and this turn's own sizing and budget.
    pub fn capture_turn(
        preflop: Study,
        flop: &Fit,
        index: usize,
        example: [Card; 2],
        card: Card,
        turn: RoundSetup,
    ) -> Result<Self, String> {
        if !turn.moves.is_empty() {
            return Err("Leave the turn moves empty.".into());
        }
        let mut study = Self::record(preflop, &[flop], index, example)?;
        study.board.push(card);
        study.rounds.push(turn);
        study.validate()?;
        Ok(study)
    }

    /// Drop later actions and the river before opening a two-street game.
    pub fn turn_start(&self) -> Result<Self, String> {
        self.validate()?;
        if self.board.len() < 4 {
            return Err("Choose a turn first.".into());
        }
        let mut start = self.clone();
        start.board.truncate(4);
        start.rounds.truncate(2);
        start.rounds[1].moves.clear();
        start.validate()?;
        Ok(start)
    }

    fn record(
        preflop: Study,
        fits: &[&Fit],
        index: usize,
        example: [Card; 2],
    ) -> Result<Self, String> {
        let final_fit = fits.last().ok_or("No board study to save.")?;
        let last = final_fit.policy();
        let board = last.board();
        if fits.len() + 2 != board.cards().len() {
            return Err("Include every fitted street.".into());
        }
        let line = board.line();
        let prefix = line.earlier(Street::Preflop).unwrap();
        let (&(_, close), early) = prefix.split_last().ok_or("Missing preflop move.")?;
        if early
            .iter()
            .map(|&(_, a)| a)
            .ne(preflop.line.iter().copied())
            || line.game() != &preflop.game
        {
            return Err("The preflop setup and board play differ.".into());
        }
        let mut rounds = Vec::new();
        let current = last.actions(index)?;
        for (i, f) in fits.iter().enumerate() {
            let b = f.policy().board();
            if b.cards() != &board.cards()[..i + 3]
                || b.line().game() != line.game()
                || !line.actions().starts_with(b.line().actions())
                || f.plan().start() != b.proposals().start
            {
                return Err("Use the original fits in order, with default deal offsets.".into());
            }
            let (street, levels) = match i {
                0 => (Street::Flop, &b.sizes().flop),
                1 => (Street::Turn, &b.sizes().turn),
                _ => (Street::River, &b.sizes().river),
            };
            let actions = line.earlier(street).unwrap_or(&current);
            let moves = actions.iter().map(|&(_, m)| m).collect();
            rounds.push(RoundSetup {
                levels: levels.clone(),
                config: f.plan().config(),
                moves,
            });
        }
        Ok(Self {
            preflop,
            close,
            board: board.cards().to_vec(),
            example,
            rounds,
        })
    }

    /// Reuse the preflop reply for this setup. Supplying another
    /// strategy for the same game and prefix changes all later prices.
    /// Cancellation returns no partially rebuilt line.
    pub fn rebuild(
        &self,
        reply: &Profile,
        stop: &AtomicBool,
        mut report: impl FnMut(Street, Progress),
    ) -> Result<Option<Vec<Rebuilt>>, String> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let line = self.start_line(reply)?;
        let mut rebuilt = Vec::<Rebuilt>::new();
        for (i, r) in self.rounds.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let street = [Street::Flop, Street::Turn, Street::River][i];
            let board = if let Some(last) = rebuilt.last() {
                last.fit.advance(
                    *last.path.last().unwrap(),
                    self.board[i + 2],
                    r.levels.clone(),
                    Self::MAX_NODES,
                )?
            } else {
                line.flop(
                    self.board[..3].try_into().unwrap(),
                    r.levels.clone(),
                    Self::MAX_NODES,
                )?
            };
            let mut node = board.tree().root();
            let mut path = vec![node.index()];
            for &m in &r.moves {
                node = node.play(node.actor().ok_or("The line is already complete.")?, m)?;
                path.push(node.index());
            }
            let Some(fit) = train(Arc::new(board), r.config, stop, |p| report(street, p))? else {
                return Ok(None);
            };
            rebuilt.push(Rebuilt {
                fit: Arc::new(fit),
                path,
            });
        }
        Ok((!stop.load(Ordering::Relaxed)).then_some(rebuilt))
    }

    pub(in crate::table) fn start_line(&self, reply: &Profile) -> Result<super::Line, String> {
        self.validate()?;
        if reply.game() != &self.preflop.game
            || reply
                .fixed()
                .steps()
                .iter()
                .map(|s| s.action)
                .ne(self.preflop.line.iter().copied())
        {
            return Err("Solve the saved preflop decision first.".into());
        }
        Ok(reply.to_flop(&[self.close])?)
    }

    /// Reproduce just the inputs to a turn study. Keep the saved
    /// preflop and flop decisions. A later street in the file is never
    /// used to infer private cards, the next action or the river.
    pub fn rebuild_turn(
        &self,
        reply: &Profile,
        stop: &AtomicBool,
        report: impl FnMut(Progress),
    ) -> Result<Option<super::Board>, String> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let line = self.start_line(reply)?;
        let turn = self
            .rounds
            .get(1)
            .ok_or("Save a study with a turn card first.")?;
        let flop = &self.rounds[0];
        let board = line.flop(
            self.board[..3].try_into().unwrap(),
            flop.levels.clone(),
            Self::MAX_NODES,
        )?;
        let mut node = board.tree().root();
        for &m in &flop.moves {
            node = node.play(node.actor().ok_or("The flop is already complete.")?, m)?;
        }
        let index = node.index();
        let Some(f) = train(Arc::new(board), flop.config, stop, report)? else {
            return Ok(None);
        };
        let result = f.advance(index, self.board[3], turn.levels.clone(), Self::MAX_NODES)?;
        Ok((!stop.load(Ordering::Relaxed)).then_some(result))
    }
}
