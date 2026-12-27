//! Run `cargo run --locked --release --example omaha_train`.
//! Compare the same price with a river still to come and with a blank visible.
use wsolver::{
    equity::omaha::{
        deals,
        postflop::{Betting, Prepared, TrainOptions},
    },
    pot_limit::{Action, Game, Menu, Round, Street},
};

fn show(start: Street, board: &str) -> Result<(), String> {
    let cancel = false.into();
    let hands = ["QhQdJh3s", "KhKs9h8d,QcJs9s8c"];
    let deals = deals::exact(board, hands, Default::default(), &cancel)?.unwrap();
    let round = Round {
        open: [
            Menu::default(),
            Menu {
                percent: vec![100],
                all_in: false,
            },
        ],
        ..Default::default()
    };
    let game = Game {
        start,
        pot: 100,
        stacks: [150; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: round.clone(),
        river: round,
    };
    let betting = Betting::new(&game, 64)?;
    let layout = Prepared::new(&betting, &deals, Default::default(), &cancel)?.unwrap();
    let options = TrainOptions {
        max_iterations: 4096,
        target_pct: None,
        ..Default::default()
    };
    let estimate = layout.train_estimate(options)?;
    let result = layout.train(options, &cancel, |_| {})?.unwrap();
    let reply = layout
        .tree()
        .replay(&[(0, Action::Check), (1, Action::Bet(100))])?;
    // One OOP holding, one visible board and one decision across all hidden deals.
    let row = layout.rows(reply.index()).unwrap().next().unwrap();
    let hand = result.report.row(row.index).unwrap();
    println!(
        "\n{board}  {} faces 100 across {} deals",
        hands[0],
        row.worlds.len()
    );
    println!(
        "{} rounds  {:?}  {} bytes budgeted  mean response gain {:.4}% of pot",
        result.iterations, result.stopped, estimate.total_bytes, result.report.gap_pct
    );
    if let Some(ev) = hand.action_ev {
        println!("Average frequency and EV with this strategy");
        for (((action, _), p), v) in reply.choices().zip(&result.strategy[row.cells]).zip(ev) {
            println!("{action:?}  {:.2}%  {v:+.4} ticks", 100. * p);
        }
    } else {
        println!("The betting range never reaches this decision.");
    }
    Ok(())
}

fn main() -> Result<(), String> {
    println!("A river call costs 100 to contest 300. Queens need to win one time in three.");
    println!("On the turn, a call leaves 50 ticks for river betting.");
    show(Street::Turn, "KcTd7h4s")?;
    println!("\nStart again on a blank river with the original pot, stacks and ranges.");
    show(Street::River, "KcTd7h4s2c")
}
