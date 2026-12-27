//! Run `cargo run --release --locked --example omaha_profile`.
use chop_solver::cards::parse_board;
use wsolver::{
    equity::omaha::{
        deals, parse_hand,
        postflop::{Betting, Prepared},
    },
    pot_limit::{Action, Game, Menu, Round, Street},
};

fn main() -> Result<(), String> {
    let stop = false.into();
    let board = "Ah7h2c3d";
    let hand = "KhQhJcTc";
    let ranges = [hand, "Ac7d6s5s,QcQsJdTd:0.25"];
    let deals = deals::exact(board, ranges, Default::default(), &stop)?.unwrap();
    let shove = Menu {
        percent: vec![100],
        all_in: false,
    };
    let game = Game {
        start: Street::Turn,
        pot: 10,
        stacks: [10; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: Round {
            open: [Menu::default(), shove],
            ..Default::default()
        },
        river: Round::default(),
    };
    let betting = Betting::new(&game, 16)?;
    let layout = Prepared::new(&betting, &deals, Default::default(), &stop)?.unwrap();
    // Check, then IP bets the pot 75% with each holding. OOP calls half.
    let ip = layout.tree().root().play(0, Action::Check)?;
    let mut policy = layout.uniform();
    for row in layout.rows(ip.index()).unwrap() {
        policy[row.cells].copy_from_slice(&[0.25, 0.75]);
    }
    let report = layout.evaluate(&policy, &stop)?.unwrap();
    let reply = ip.play(1, Action::Bet(10))?;
    let row = layout
        .lookup(reply.index(), parse_hand(hand)?, &parse_board(board)?)
        .unwrap();
    let result = report.row(row.index).unwrap();
    println!(
        "{hand} on {board} faces 10 across {} possible deals",
        row.worlds.len()
    );
    for ((action, _), ev) in reply.choices().zip(result.action_ev.unwrap()) {
        println!("{action:?}  {ev:+.4} ticks");
    }
    for (name, value) in ["OOP", "IP"].into_iter().zip(report.seats) {
        println!(
            "{name}  EV {:+.4}  best response {:+.4}  gain {:.4} ticks",
            value.ev, value.best_response_ev, value.gain
        );
    }
    println!("Mean gain {:.4}% of starting pot", report.gap_pct);
    Ok(())
}
