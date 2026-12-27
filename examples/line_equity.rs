//! Run `cargo run --release --locked --example line_equity`.
//! Aces always bet, kings check and threes bluff a quarter of the time.
//! IP's AsAh blocks the value bet, so it faces only bluffs.
use chop_solver::cards::card_name;
use std::sync::atomic::AtomicBool;
use wsolver::{equity::Options, navigation::Tree};

fn main() -> Result<(), String> {
    let spot = wsolver::from_json(
        br#"{
        "board":"Qs 9h 4d 2c 6s","pot":10,"stack":40,
        "oop_range":"AsAd,KhKc:0.5,3d3s:0.5","ip_range":"AsAh,TsTd:0.5",
        "river":{"bet":[50],"allin":false},"raise_cap":0,
        "target_exploitability":0.1,"max_iterations":100,
        "locks":[
            {"line":[],"hands":"AA","strategy":{"bet:5":1}},
            {"line":[],"hands":"KK","strategy":{"check":1}},
            {"line":[],"hands":"33","strategy":{"bet:5":0.25,"check":0.75}}
        ]
    }"#,
    )?;
    let solved = Tree::new(spot)?.solve()?;
    let reply = solved.tree().decision(&["bet:5"])?;
    let cancel = AtomicBool::new(false);
    for (label, index) in [("River start", 0), ("Facing a 5 bb bet", reply.index)] {
        let Some(report) = solved.line_equity(index, Options::default(), &cancel)? else {
            println!("{label} is unreachable");
            continue;
        };
        println!("{label}  ·  showdown equity with no further betting");
        for (seat, player) in ["OOP", "IP"].into_iter().zip(report.players) {
            let high: f64 = player
                .combos
                .iter()
                .filter(|row| row.outcome.equity() >= 0.5)
                .map(|row| row.reach)
                .sum();
            println!(
                "{seat}  {:.2}% equity, {:.2}% of deals at or above 50% equity",
                player.overall.equity() * 100.,
                high * 100.
            );
            for row in player.combos {
                let cards = row.hand.cards.map(card_name).concat();
                println!(
                    "  {cards}  {:.2}% of deals  {:.2}% equity",
                    row.reach * 100.,
                    row.outcome.equity() * 100.
                );
            }
        }
    }
    println!("AsAh rules out AsAd. With kings checking, those aces face only the bluff.");
    Ok(())
}
