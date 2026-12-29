//! How often should queens call if a missed draw bluffs too much?
//! Run `cargo run --release --locked --example omaha_locks`.
//! The locked gap concerns play under the assumptions. The free gap
//! prices the same strategy if both players can change any decision.

use chop_solver::cards::parse_board;
use std::sync::atomic::AtomicBool;
use wsolver::{
    equity::omaha::{
        deals, parse_hand,
        postflop::{Betting, Lock, Prepared, TrainOptions},
    },
    pot_limit::{
        Action::{Bet, Call, Check},
        Game, Menu, Round, Street,
    },
};

const BOARD: &str = "KcTd7h4s2c";
const QUEENS: &str = "QhQdJh3s";
const KINGS: &str = "KhKs9h8d";
const MISS: &str = "QcJs9s8c";

fn main() -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    let rules = Game {
        start: Street::River,
        pot: 100,
        stacks: [500; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: Round::default(),
        river: Round {
            open: [
                Menu::default(),
                Menu {
                    percent: vec![100],
                    all_in: false,
                },
            ],
            ..Round::default()
        },
    };
    let hands = format!("{KINGS},{MISS}");
    let deals = deals::exact(BOARD, [QUEENS, &hands], Default::default(), &cancel)?.unwrap();
    let tree = || Betting::new(&rules, 6);
    let free = tree()?;
    let original = Prepared::new(&free, &deals, Default::default(), &cancel)?.unwrap();
    let board = parse_board(BOARD)?;
    let lock = |hand, bet| Lock {
        line: vec![(0, Check)],
        board: board.clone(),
        hand,
        strategy: vec![(Check, 1. - bet), (Bet(100), bet)],
    };
    let kings = parse_hand(KINGS)?;
    let missed = parse_hand(MISS)?;
    let facing = free.tree().replay(&[(0, Check), (1, Bet(100))])?;
    let queens = original
        .lookup(facing.index(), parse_hand(QUEENS)?, &board)
        .unwrap();
    let call = facing.choices().position(|(a, _)| a == Call(100)).unwrap();

    println!(
        "miss_bet_pct,bluffs_among_bets_pct,call_ev_chips,call_pct,locked_gap_pct,free_gap_pct"
    );
    for p in [0., 0.25, 0.50, 0.75, 1.] {
        let betting = tree()?.with_locks([lock(kings, 1.), lock(missed, p)])?;
        let game = Prepared::new(&betting, &deals, Default::default(), &cancel)?.unwrap();
        let trained = game
            .train_alternating(
                TrainOptions {
                    max_iterations: 4096,
                    target_pct: Some(0.0001),
                    ..Default::default()
                },
                &cancel,
                |_| {},
            )?
            .unwrap();
        // With equal starting weights, one part kings always bets
        // alongside p parts of the draw. Calling wins 200 or loses 100.
        // At p = 1/2 any call frequency has the same locked value.
        let bluffs = p / (1. + p);
        let hand = trained.report.row(queens.index).unwrap();
        let price = hand.action_ev.unwrap()[call];
        let call_rate = trained.strategy[queens.cells.start + call];
        let unrestricted = original.evaluate(&trained.strategy, &cancel)?.unwrap();
        println!(
            "{:.0},{:.4},{:.4},{:.8},{:.8},{:.8}",
            100. * p,
            100. * bluffs,
            price,
            100. * call_rate,
            trained.report.gap_pct,
            unrestricted.gap_pct
        );
    }
    Ok(())
}
