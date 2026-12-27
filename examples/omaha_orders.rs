//! Run `cargo run --locked --release --example omaha_orders`.
use wsolver::{
    equity::omaha::{
        deals,
        postflop::{Betting, Prepared, Schedule, Solution, TrainOptions},
    },
    pot_limit::{Action, Game, Menu, Round, Street},
};

fn river() -> Result<(Betting, deals::Plan), String> {
    let deals = deals::exact(
        "KcTd7h4s2c",
        ["QhQdJh3s", "KhKs9h8d,QcJs9s8c"],
        Default::default(),
        &false.into(),
    )?
    .unwrap();
    let mut river = Round::default();
    river.open[1] = Menu {
        percent: vec![100],
        all_in: false,
    };
    let game = Game {
        start: Street::River,
        pot: 100,
        stacks: [150; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: Round::default(),
        river,
    };
    Ok((Betting::new(&game, 16)?, deals))
}

fn main() -> Result<(), String> {
    let cancel = false.into();
    let (betting, deals) = river()?;
    let game = Prepared::new(&betting, &deals, Default::default(), &cancel)?.unwrap();
    let options = TrainOptions {
        schedule: Schedule::Stock,
        max_iterations: 4096,
        target_pct: None,
        ..Default::default()
    };
    println!("Finite PLO4 river only. IP can check or bet the pot against queens.");
    println!("At equilibrium OOP calls half the time and earns 25 ticks on average.");
    let facing = game
        .tree()
        .replay(&[(0, Action::Check), (1, Action::Bet(100))])?;
    let row = game.row(facing.index(), 0).unwrap();
    let call_index = facing
        .choices()
        .position(|(action, _)| action == Action::Call(100))
        .unwrap();
    let show = |label: &str, s: Solution| {
        let call = s.strategy[row.cells.start + call_index];
        println!(
            "{label}\n  {} Stock rounds  Call {:.3}%  OOP EV {:.5} ticks  Mean best-response gain {:.6}% of pot",
            s.iterations,
            100. * call,
            s.report.seats[0].ev,
            s.report.gap_pct
        );
    };
    show(
        "Simultaneous (same frozen policy)",
        game.train(options, &cancel, |_| {})?.unwrap(),
    );
    show(
        "Alternating (OOP first, IP sees updated OOP)",
        game.train_alternating(options, &cancel, |_| {})?.unwrap(),
    );
    Ok(())
}

#[test]
fn ip_sees_the_new_call_before_updating_its_bluff() -> Result<(), String> {
    let cancel = false.into();
    let (betting, deals) = river()?;
    let game = Prepared::new(&betting, &deals, Default::default(), &cancel)?.unwrap();
    let options = TrainOptions {
        max_iterations: 2,
        ..Default::default()
    };
    let ip = game.tree().root().play(0, Action::Check)?;
    let bluff = deals.worlds().iter().position(|w| w.order.is_gt()).unwrap();
    let bet = game.row(ip.index(), bluff).unwrap().cells.start + 1;
    let same = game.train(options, &cancel, |_| {})?.unwrap();
    let fresh = game.train_alternating(options, &cancel, |_| {})?.unwrap();
    // Uniform calls leave a bluff indifferent. Against a pure call IP
    // checks next round, leaving only the first half-bet weighted by (2/3)^3.
    assert_eq!(same.strategy[bet], 0.5);
    assert!((fresh.strategy[bet] - 4. / 35.).abs() < 1e-14);
    Ok(())
}
