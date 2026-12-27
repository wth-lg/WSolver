//! Run `cargo run --release --example omaha` for three deals, or pass
//! `BOARD RANGE1 RANGE2 [THREADS [MAX_EVALUATIONS]]`. For example,
//!
//! ```text
//! cargo run --release --example omaha -- Ah7h2c3c 'KhQhJcTc:0.5,AdAs9d8d' Ac7d6s5s
//! ```
//!
//! Reach is a combo's share of legal deals. Each selection uses the board
//! as dealt so far. Equity includes every legal completion and half of ties.

use chop_solver::cards::{Card, card_name};
use wsolver::equity::{Options, Outcome, omaha};

fn cards(hand: &[Card]) -> String {
    hand.iter().copied().map(card_name).collect()
}

fn show(result: Outcome) {
    println!(
        "win {:.6}%  tie {:.6}%  loss {:.6}%  equity {:.6}%",
        result.win * 100.,
        result.tie * 100.,
        result.loss * 100.,
        result.equity() * 100.
    );
}

fn deal(board: &str, ranges: [&str; 2], options: Options) -> Result<(), String> {
    let start = std::time::Instant::now();
    let result = omaha::calculate(board, ranges, options)?;
    println!(
        "{board}  evaluations={}  showdowns={}  elapsed={:?}",
        result.evaluations,
        result.showdowns,
        start.elapsed()
    );
    for (i, player) in result.players.iter().enumerate() {
        print!("Player {} ({} live)  ", i + 1, player.combos.len());
        show(player.overall);
        for row in player.combos.iter().take(8) {
            let best = omaha::best_five(&result.board, row.hand.cards)?;
            print!(
                "  {}  reach {:.6}%  ",
                cards(&row.hand.cards),
                row.reach * 100.
            );
            show(row.outcome);
            println!(
                "    {:?} with {} + {}",
                best.category,
                cards(&best.hole),
                cards(&best.board)
            );
        }
        if player.combos.len() > 8 {
            println!("  ... {} more combos", player.combos.len() - 8);
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut options = Options::default();
    match args.as_slice() {
        [] => {
            println!("Hold'em ties on the royal flush board. Omaha requires two hole cards.");
            deal("AhKhQhJhTh", ["9h8h2c3d", "AsAdKcKd"], options)?;
            println!("\nHeart draw against a weighted range. The board blocks AhJsKsQd.");
            deal(
                "Ah7h2c",
                [
                    "KhQhJcTc:0.5,AdAs9d8d,AhJsKsQd",
                    "Ac7d6s5s,KhTh9s8s:0.5,Ad7s6d5d:0.25",
                ],
                options,
            )?;
            println!("\nSplit pot. Both hands make a five-high straight.");
            deal("2c3d4h9sKd", ["As5sKhQh", "Ac5hJcJd"], options)
        }
        [board, first, second, rest @ ..] if rest.len() <= 2 => {
            if let Some(value) = rest.first() {
                options.threads = value.parse().map_err(|_| "expected a thread count")?;
            }
            if let Some(value) = rest.get(1) {
                options.max_evaluations =
                    value.parse().map_err(|_| "expected an evaluation limit")?;
            }
            deal(board, [first, second], options)
        }
        _ => Err("usage: omaha BOARD RANGE1 RANGE2 [THREADS [MAX_EVALUATIONS]]".into()),
    }
}
