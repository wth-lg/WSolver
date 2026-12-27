//! Run `cargo run --release --locked --example equity` for a weighted turn.
//! Supply BOARD RANGE1 RANGE2 [THREADS [MAX_EVALUATIONS]] to change the deal.
//!
//! ```text
//! cargo run --release --locked --example equity -- AhKhQhJhTh 2s3s 4c5c
//! cargo run --release --locked --example equity -- 'Qs 9h 4d' 'QQ,AQs:0.5' 'TT+,KQs' 4
//! ```
//!
//! Percentages include every legal runout. Reach is each combo's share of
//! legal deals after card removal. Equity awards half the pot on ties.

use chop_solver::cards::card_name;
use wsolver::equity::{Options, Outcome, calculate};

fn show(result: Outcome) {
    println!(
        "win {:.6}%  tie {:.6}%  loss {:.6}%  equity {:.6}%",
        result.win * 100.,
        result.tie * 100.,
        result.loss * 100.,
        result.equity() * 100.
    );
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut options = Options::default();
    let (board, ranges) = match args.as_slice() {
        [] => (
            "2c3d4h5s",
            ["AsAd,6c6d:0.5,2c2d", "AsAd,AcAh:0.25,6cKh:0.5"],
        ),
        [board, first, second, rest @ ..] if rest.len() <= 2 => {
            if let Some(value) = rest.first() {
                options.threads = value.parse().map_err(|_| "expected a thread count")?;
            }
            if let Some(value) = rest.get(1) {
                options.max_evaluations =
                    value.parse().map_err(|_| "expected an evaluation limit")?;
            }
            (board.as_str(), [first.as_str(), second.as_str()])
        }
        _ => return Err("usage: equity BOARD RANGE1 RANGE2 [THREADS [MAX_EVALUATIONS]]".into()),
    };
    let start = std::time::Instant::now();
    let result = calculate(board, ranges, options)?;
    println!(
        "{board}  {} evaluations in {:?}",
        result.evaluations,
        start.elapsed()
    );
    for (i, player) in result.players.iter().enumerate() {
        print!(
            "Player {} ({} classes, {} combos)  ",
            i + 1,
            player.classes.len(),
            player.combos.len()
        );
        show(player.overall);
        for row in player.combos.iter().take(8) {
            let [a, b] = row.hand.cards.map(card_name);
            print!("  {a}{b}  reach {:.6}%  ", row.reach * 100.);
            show(row.outcome);
        }
        if player.combos.len() > 8 {
            println!("  ... {} more combos", player.combos.len() - 8);
        }
    }
    Ok(())
}
