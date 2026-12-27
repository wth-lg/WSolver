//! Run `cargo run --locked --release --example omaha_line`.
//! Train the `omaha_train` turn once and follow it through showdown.
use chop_solver::cards::{card_name, parse_card};
use wsolver::{
    equity::omaha::{
        deals,
        postflop::{
            Betting, TrainOptions,
            navigation::{Explorer, Next, Step::*},
        },
    },
    pot_limit::{Action::*, Game, Menu, Round, Street},
};

fn main() -> Result<(), String> {
    let cancel = false.into();
    let ranges = ["QhQdJh3s", "KhKs9h8d,QcJs9s8c"];
    let plan = deals::exact("KcTd7h4s", ranges, Default::default(), &cancel)?.unwrap();
    let pot = Menu {
        percent: vec![100],
        all_in: false,
    };
    let round = Round {
        open: [Menu::default(), pot],
        ..Default::default()
    };
    let game = Game {
        start: Street::Turn,
        pot: 100,
        stacks: [150; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: round.clone(),
        river: round,
    };
    let options = TrainOptions {
        max_iterations: 4096,
        target_pct: None,
        ..Default::default()
    };
    let solved = Explorer::solve(
        Betting::new(&game, 64)?,
        plan,
        Default::default(),
        options,
        &cancel,
        |_| {},
    )?
    .unwrap();
    let solution = solved.solution();
    let report = &solution.report;
    println!(
        "KcTd7h4s   {} rounds   OOP EV {:+.3} ticks   gap {:.4}% of pot",
        solution.iterations, report.seats[0].ev, report.gap_pct
    );

    let line = [
        Play(0, Check),
        Play(1, Bet(100)),
        Play(0, Call(100)),
        Deal(parse_card("2c")?),
        Play(0, Check),
        Play(1, Bet(50)),
        Play(0, Call(50)),
    ];
    let turn = solved.replay(&line[..2])?;
    println!("Queens face 100 after checking. EVs are net ticks from the start.");
    if let Next::Act { actions, hands, .. } = turn.next {
        let queens = &hands[0];
        if let Some(ev) = queens.metrics.action_ev {
            for (((action, _), p), value) in actions.iter().zip(queens.policy).zip(ev) {
                println!("{action:?}  {:.2}%  {value:+.4}", p * 100.);
            }
        }
    }
    if let Next::Deal(cards) = solved.replay(&line[..3])?.next {
        println!(
            "After the call, {} possible rivers across both ranges",
            cards.len()
        );
        for (card, p) in cards {
            let name = card_name(card);
            if matches!(name.as_str(), "Kh" | "Qc" | "2c") {
                println!("{name}  {:.3}%", p * 100.);
            }
        }
    }
    let river = solved.replay(&line[..5])?;
    println!(
        "2c, OOP checks. Pot {} with {:?} behind",
        river.pot, river.behind
    );
    if let Next::Act { actions, .. } = river.next {
        for (action, p) in actions {
            println!("IP {action:?}  {:.2}%", p * 100.);
        }
    }
    if let Next::Showdown { net } = solved.replay(&line)?.next {
        println!(
            "After bet 50 and call, expected net ticks OOP {:+.3}, IP {:+.3}",
            net[0], net[1]
        );
    }
    Ok(())
}
