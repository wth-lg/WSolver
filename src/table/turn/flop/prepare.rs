use super::{AtomicBool, Budget, Card, FlopStudy, Game, Linked, Ordering, Precision, ThreadPool};
use crate::table::{
    external::board::BoardStudy,
    streets::{Level, Size, Sizes},
};
use std::sync::Arc;

/// A checked game without the expensive payoff or policy arrays.
pub struct Prepared {
    start: Linked,
    sizes: Sizes,
    turns: Vec<Card>,
    budget: Budget,
}

impl FlopStudy {
    /// The same 34 starting flops used by the comparison command. Odd
    /// numbers use a single raise. Even numbers limit the turn to two
    /// cards after a 4-bet. A restricted turn is common knowledge.
    pub fn numbered(id: usize) -> Result<Self, String> {
        use crate::table::external::board::presets;
        if !(1..=2 * presets::TURN_BOARDS.len()).contains(&id) {
            return Err("Choose a flop case from 1 to 34.".into());
        }
        let large = id.is_multiple_of(2);
        let base = presets::turn_case(presets::turn_number((id - 1) / 2, large, false)?)?;
        let mut turns = vec![];
        if large {
            turns.push(base.board[3]);
            let other = (0..52)
                .rev()
                .find(|c| !base.board.contains(c) && !base.example.contains(c))
                .unwrap();
            turns.push(other);
        }
        FlopStudy::half_pot(base, turns)
    }

    /// Both lessons start with top pair on Qs 8h 3c. The smaller pot
    /// uses every turn. The six-seat lesson compares the 4s and As.
    pub fn lesson(four_bet: bool) -> Result<Self, String> {
        use crate::table::external::board::presets;
        if four_bet {
            Self::half_pot(presets::four_bet()?, vec![11, 51])
        } else {
            Self::half_pot(presets::heads_up()?, vec![])
        }
    }
    /// One half-pot bet on each street. Only the preflop recipe,
    /// first three board cards and viewer hand survive the import.
    /// An empty turn list includes the full deck.
    pub fn half_pot(mut source: BoardStudy, turns: Vec<Card>) -> Result<Self, String> {
        source.validate()?;
        source.board.truncate(3);
        source.rounds.truncate(1);
        let level = || {
            vec![Level {
                common: vec![Size::Pot(5000)],
                overrides: vec![],
            }]
        };
        source.rounds[0].moves.clear();
        source.rounds[0].levels = level();
        let setup = Self {
            source,
            turns,
            turn: level(),
            river: level(),
            method: "dcfr-plus".to_owned(),
            rounds: 64,
            workers: 8,
            memory_mib: crate::MAX_SOLVE_MIB,
            compact: true,
            small_play: false,
            shared_weights: None,
            goal_bp: None,
        };
        setup.validate()?;
        Ok(setup)
    }

    /// Recover the fixed earlier policy, then check the card distribution
    /// and return a size estimate, even when the solve would not fit.
    pub fn prepare(
        &self,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Prepared>, String> {
        let Some(start) = self.rebuild(stop)? else {
            return Ok(None);
        };
        let sizes = start.sizes(self.turn.clone(), self.river.clone())?;
        let Some(mut budget) =
            start
                .deal()
                .budget(start.chips(), &sizes, &self.turns, pool, stop)?
        else {
            return Ok(None);
        };
        if let Some(mode) = self.shared_weights {
            budget.select_index(mode);
        } else if budget.training_bytes(self.precision()) > self.memory_mib << 20
            && budget.storage_in(true, self.precision()) < budget.training_bytes(self.precision())
        {
            // Even one or two turns can benefit when direct rows do not fit.
            budget.select_index(true);
        }
        Ok(Some(Prepared {
            start,
            sizes,
            turns: self.turns.clone(),
            budget,
        }))
    }
}

impl Prepared {
    /// Switch between time and space without rebuilding the ranges.
    /// Original two-seat games already have no dense matrices.
    pub fn share_weights(&mut self, enabled: bool) {
        self.budget.select_index(enabled);
    }

    pub fn start(&self) -> &Linked {
        &self.start
    }
    pub fn budget(&self) -> Budget {
        self.budget
    }
    pub fn bytes(&self, compact: bool) -> usize {
        self.budget.required(compact)
    }

    /// Consume the exact menus, ranges and card pool used in the estimate.
    /// Only training precision and the memory ceiling may change here.
    pub fn build(
        &self,
        bytes: usize,
        compact: bool,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Arc<Game>>, &'static str> {
        self.build_in(bytes, Precision::history(compact), pool, stop)
    }

    pub fn build_in(
        &self,
        bytes: usize,
        precision: Precision,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Arc<Game>>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if self.budget.training_bytes(precision) > bytes {
            return Err(
                "Choose fewer bets or turns, compact history or a larger memory allowance.",
            );
        }
        self.start
            .deal()
            .expand(
                self.start.chips(),
                &self.sizes,
                &self.turns,
                self.budget,
                pool,
                stop,
            )
            .map(|v| v.map(Arc::new))
    }
}
