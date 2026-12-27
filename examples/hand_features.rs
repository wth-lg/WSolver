//! Run with `cargo run --release --locked --example hand_features`.
use chop_solver::cards::{card_name, parse_board, parse_card};
use wsolver::equity::features::describe;

fn names(mask: u64) -> String {
    (0..52)
        .filter(|c| mask & (1 << c) != 0)
        .map(card_name)
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() -> Result<(), String> {
    println!("Immediate completions only. A better hand can still lose.");
    for (board, a, b) in [
        ("7h 8h 2s", "9h", "Th"),
        ("Ac 2h 3s", "4c", "Ad"),
        ("3c 5d 7s Kd", "6h", "9c"),
        ("Kh 8s 3c", "8d", "8h"),
        ("Kh 8s 8c", "8d", "Ah"),
        ("2s 3h 4d 5c", "Kh", "Qs"),
        ("2s 3h 4d 5c", "6h", "Ks"),
        ("Ah Kh Qh Jh Th", "2c", "2d"),
    ] {
        let public = parse_board(board)?;
        let hand = describe(&public, [parse_card(a)?, parse_card(b)?])?;
        println!(
            "\n{a}{b} on {board}   {}   {}",
            hand.label(),
            hand.best_five.map(card_name).join(" ")
        );
        if hand.plays_board() {
            println!("Plays the board");
        } else if !hand.kickers().is_empty() {
            println!(
                "Kickers [{}]",
                hand.kickers()
                    .iter()
                    .copied()
                    .map(card_name)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
        let d = hand.draws;
        if public.len() < 5 && d.completions() | d.redraws == 0 {
            println!("No private straight or flush completion");
        }
        if d.completions() != 0 {
            println!(
                "Straight [{}]   Flush [{}]   {} distinct",
                names(d.straight),
                names(d.flush),
                d.completions().count_ones()
            );
        }
        if d.straight & d.flush != 0 {
            println!("Shared [{}]", names(d.straight & d.flush));
        }
        if d.redraws != 0 {
            println!("Redraws [{}]", names(d.redraws));
        }
    }
    Ok(())
}
