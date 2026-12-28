use super::super::{deals, postflop::Betting};
use crate::pot_limit::{
    Round,
    preflop::{Flop, Ledger},
};
use chop_solver::cards::parse_board;
use std::sync::atomic::AtomicBool;

/// A PLO4 high cash study conditional on one preflop line and one flop.
/// The supplied weights already include each seat's own action likelihoods.
/// No preflop policy is inferred. Postflop values start with the contested
/// pot. Subtract [Flop::paid] once for whole-hand net ticks.
pub struct FlopStudy<'a> {
    flop: Flop,
    betting: Betting,
    board: &'a str,
    ranges: [&'a str; 2],
    options: deals::Options,
    estimate: deals::Estimate,
}

impl<'a> FlopStudy<'a> {
    /// Pass [reached ranges](super::super::parse_range) in original seat
    /// order and flop, turn and river menus in OOP, IP order. Omit zero
    /// weights. Leave public and opposing card removal to the deal planner.
    ///
    /// Build only the node-limited betting tree and quote the deal plan
    /// without crossing ranges. Oversized plans can still be quoted.
    pub fn quote(
        ledger: Ledger,
        rounds: [Round; 3],
        board: &'a str,
        reached: [&'a str; 2],
        options: deals::Options,
        max_nodes: usize,
    ) -> Result<Self, String> {
        let flop = ledger.flop(rounds)?;
        let ranges = flop.seats.map(|i| reached[i]);
        let estimate = deals::estimate(board, ranges, options.threads)?;
        if parse_board(board)?.len() != 3 {
            return Err("Supply exactly three flop cards.".into());
        }
        let betting = Betting::new(&flop.game, max_nodes)?;
        Ok(Self {
            flop,
            betting,
            board,
            ranges,
            options,
            estimate,
        })
    }

    pub fn flop(&self) -> &Flop {
        &self.flop
    }

    /// Inspect the legal actions and node count before building any deals.
    pub fn betting(&self) -> &Betting {
        &self.betting
    }

    /// Original range text in postflop order, BB then button.
    pub fn ranges(&self) -> [&'a str; 2] {
        self.ranges
    }

    /// Upper bounds before private collisions. Excludes betting and training.
    pub fn estimate(&self) -> deals::Estimate {
        self.estimate
    }

    /// Enforce the quoted deal budget and check joint support. [deals::exact]
    /// normalizes compatible products across ordered runouts. Returns None
    /// on cancellation. Supply separate training limits when passing both
    /// outputs to [Explorer::solve](super::super::postflop::navigation::Explorer::solve).
    pub fn build(self, cancel: &AtomicBool) -> Result<Option<(Betting, deals::Plan)>, String> {
        Ok(deals::exact(self.board, self.ranges, self.options, cancel)?
            .map(|plan| (self.betting, plan)))
    }
}

#[test]
fn button_first_input_becomes_big_blind_first_on_the_flop() -> Result<(), String> {
    use crate::pot_limit::{Action::*, preflop::Game};
    let game = Game {
        button: 0,
        stacks: [60, 66],
        small_blind: 1,
        big_blind: 2,
    };
    let line = game.replay(&[(0, RaiseTo(6)), (1, Call(4))])?;
    let mut rounds: [Round; 3] = Default::default();
    rounds[0].open[0].percent = vec![10, 100];
    let study = FlopStudy::quote(
        line,
        rounds,
        "Kc Td 7h",
        ["KhKs9h8d", "QhQdJh3s:0.5,KcKd4c3c"],
        Default::default(),
        8,
    )?;
    let flop = study.flop();
    assert_eq!(flop.seats, [1, 0]);
    assert_eq!(flop.paid, [6, 6]);
    assert_eq!(flop.game.stacks, [60, 54]);
    assert_eq!(study.estimate().hands, [1, 1]);
    let (betting, plan) = study.build(&false.into())?.unwrap();
    let root = betting.tree().root();
    assert!(root.play(0, Bet(1)).is_err());
    assert_eq!(root.play(0, Bet(12))?.pot(), 24);
    assert_eq!(plan.hands(deals::Seat::Oop)[0].weight, 0.5);
    Ok(())
}
