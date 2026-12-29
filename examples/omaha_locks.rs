//! How often should queens call if a missed draw bluffs too much?
//! Run `cargo run --release --locked --example omaha_locks`.
//! The locked gap concerns play under the assumptions. The free gap
//! prices the same strategy if both players can change any decision.

//! Add `-- --methods` for the free game and all five locks with nine rules.
#[path = "common/omaha.rs"]
mod comparison;
use chop_solver::cards::parse_board;
use std::sync::atomic::AtomicBool;
use wsolver::{
    equity::omaha::{
        deals, parse_hand,
        postflop::{Betting, Limits, Lock, Prepared, TrainOptions, sizing::Interval},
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
    let mut args = std::env::args().skip(1);
    let compare = match args.next().as_deref() {
        None => false,
        Some("--methods") if args.next().is_none() => true,
        _ => return Err("usage: omaha_locks [--methods]".into()),
    };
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
    let mut limits = Limits::default();
    if compare {
        limits.threads = 2;
    }
    let original = Prepared::new(&free, &deals, limits, &cancel)?.unwrap();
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

    let options = TrainOptions {
        max_iterations: 4096,
        target_pct: Some(0.0001),
        ..Default::default()
    };
    let rates = [0., 0.25, 0.5, 0.75, 1.];
    let lock_bets = |p| tree()?.with_locks([lock(kings, 1.), lock(missed, p)]);
    if compare {
        let fixed = rates
            .into_iter()
            .map(lock_bets)
            .collect::<Result<Vec<_>, _>>()?;
        let games = fixed
            .iter()
            .map(|tree| Prepared::new(tree, &deals, limits, &cancel).map(Option::unwrap))
            .collect::<Result<Vec<_>, _>>()?;
        let decision = free.tree().replay(&[(0, Check)])?;
        let bet = decision.choices().position(|(a, _)| a == Bet(100)).unwrap();
        let cell = |hand| {
            original
                .lookup(decision.index(), hand, &board)
                .unwrap()
                .cells
                .start
                + bet
        };
        let [strong, draw] = [kings, missed].map(cell);
        println!(
            "method,game,kings_bet_pct,miss_bet_pct,call_pct,call_ev_chips,rounds,stop,gap_pct,released_gap_pct,cost_low_chips,cost_high_chips"
        );
        for (name, method) in comparison::rules() {
            let mut baseline: Option<Interval> = None;
            let cases =
                std::iter::once(("free", &original)).chain(games.iter().map(|g| ("locked", g)));
            for (kind, game) in cases {
                let trained = game
                    .train_alternating(options.with_method(method), &cancel, |_| {})?
                    .unwrap();
                let report = &trained.report;
                let ip = Interval::from_responses(&rules, deals::Seat::Ip, &report.seats)
                    .ok_or("inconsistent chip values")?;

                // Value cost allows both players to adapt. Releasing the
                // locks below keeps the same strategy for measuring gains.
                let (low, high) = if let Some(free) = baseline {
                    ((free.low - ip.high).max(0.), free.high - ip.low)
                } else {
                    baseline = Some(ip);
                    (0., 0.)
                };
                let policy = &trained.strategy;
                let released = original.evaluate(policy, &cancel)?.unwrap();
                let price = report.row(queens.index).unwrap().action_ev.unwrap()[call];
                println!(
                    "{name},{kind},{},{},{},{price},{},{:?},{},{},{low},{high}",
                    policy[strong] * 100.,
                    policy[draw] * 100.,
                    policy[queens.cells.start + call] * 100.,
                    trained.iterations,
                    trained.stopped,
                    report.gap_pct,
                    released.gap_pct
                );
            }
        }
        return Ok(());
    }
    println!(
        "miss_bet_pct,bluffs_among_bets_pct,call_ev_chips,call_pct,locked_gap_pct,free_gap_pct"
    );
    for p in rates {
        let betting = lock_bets(p)?;
        let game = Prepared::new(&betting, &deals, limits, &cancel)?.unwrap();
        let trained = game.train_alternating(options, &cancel, |_| {})?.unwrap();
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
