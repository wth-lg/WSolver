//! Run `cargo run --release --locked --example plo_river`.
//! Append `-- THREADS [MAX_ITERATIONS]` to change the budgets.
//! Frequencies and chip EVs use the average policy. Reach includes the line.

use chop_solver::cards::card_name;
use wsolver::equity::omaha::river::{Options, Spot, solve};

fn show(spot: Spot<'_>, options: Options) -> Result<(), String> {
    let start = std::time::Instant::now();
    let result = solve(spot, options)?;
    let elapsed = start.elapsed();
    println!("{spot:?}");
    println!(
        "{} matchups  {:?} after {} rounds in {elapsed:?}  gap {:.6}% of pot",
        result.matchups, result.stopped, result.iterations, result.exploitability_pct
    );
    for (i, name) in ["OOP", "IP"].iter().enumerate() {
        println!(
            "{name}  EV {:.6}  best response {:.6}  gain {:.6}% of pot",
            result.ev[i], result.best_response_ev[i], result.gain_pct[i]
        );
    }
    println!("Total chip EV {:.6}", result.ev.iter().sum::<f64>());
    for node in result.nodes {
        let seat = ["OOP", "IP"][node.player];
        if node.line.is_empty() {
            println!("{seat} at root");
        } else {
            println!("{seat} after {:?}", node.line);
        }
        for row in node.combos {
            let hand = row.hand.cards.map(card_name).concat();
            print!("  {hand}  reach {:9.5}%", row.reach * 100.);
            for (i, action) in node.actions.iter().enumerate() {
                print!(
                    "  {action:?} {:8.4}% (EV {:9.4})",
                    row.strategy[i] * 100.,
                    row.ev[i]
                );
            }
            println!();
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut options = Options {
        target_pct: 0.001,
        max_iterations: 50_000,
        ..Options::default()
    };
    if let Some(threads) = args.next() {
        options.threads = threads.parse().map_err(|_| "expected a thread count")?;
    }
    if let Some(rounds) = args.next() {
        options.max_iterations = rounds.parse().map_err(|_| "expected an iteration cap")?;
    }
    if args.next().is_some() {
        return Err("usage: plo_river [THREADS [MAX_ITERATIONS]]".into());
    }
    println!("Check or bet, then fold or call. No raises or rake. {options:?}");
    println!(
        "\nForced OOP check. With equal value and air, the pot bet makes a bluff break even at 50% calls."
    );
    println!(
        "A call breaks even at one bluff per two value bets. IP bets all sets and half the air."
    );
    let polarized = Spot {
        board: "KcTd7h4s2c",
        ranges: ["QhQdJh3s", "KhKs9h8d,QcJs9s8c"],
        pot: 100.,
        stack: 150.,
        bet_fractions: &[1.],
        ip_only: true,
    };
    show(polarized, options)?;

    println!(
        "\nEither seat can bet. The board blocks KcKs4h9d and hands sharing Kh or 6d cannot meet."
    );
    println!("The 75% and pot bets both cap at 60 chips.");
    show(
        Spot {
            ranges: [
                "QhQdJh3s:0.5,KdKh5c5d:0.4,Jc9c8h6d,KcKs4h9d",
                "KhKs9h8d:0.7,QcJs9s8c,AcAd6d6s:0.3",
            ],
            stack: 60.,
            bet_fractions: &[0.33, 0.75, 1.],
            ip_only: false,
            ..polarized
        },
        options,
    )
}
