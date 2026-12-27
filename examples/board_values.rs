//! cargo run --release --locked --example board_values

use chop_solver::{
    cards::{card_name, parse_board, parse_card},
    range::parse_range,
};
use wsolver::equity::{river::Terminal, sweep::Board};

fn main() -> Result<(), String> {
    let mut cards = parse_board("2c3d4h8s")?;
    let us = parse_range("KhKs,AcAd,6s5s", &cards)?;
    let them = parse_range("KhKc:0.25,QhQd:0.75", &cards)?;
    let ranges = [us.as_slice(), them.as_slice()];
    let reach: Vec<_> = them.iter().map(|h| h.weight).collect();
    let mut fold = vec![0.; us.len()];
    // Opponent folds to our 2-chip bet into 10.
    let bet = Terminal {
        folder: Some(1),
        ..Terminal::new(10., [2., 0.])
    };
    Board::new(&cards, ranges)?.values(0, &reach, bet, &mut fold)?;

    // Compare two rivers after a call, with a half-chip deduction at showdown.
    let call = Terminal {
        deduction: 0.5,
        ..Terminal::new(10., [2.; 2])
    };
    let mut chips = vec![0.; us.len()];
    let mut mass = vec![0.; us.len()];
    println!("Unnormalized chips at the supplied opponent reach");
    for river in ["Kh", "Qs"] {
        cards.push(parse_card(river)?);
        let board = Board::new(&cards, ranges)?;
        cards.pop();
        board.compatible(0, &reach, &mut mass)?;
        board.values(0, &reach, call, &mut chips)?;
        for (i, h) in us.iter().enumerate() {
            let [a, b] = h.cards.map(card_name);
            println!(
                "{a}{b}  turn fold {:+.3}  river {river}  mass {:.2}  showdown {:+.3}",
                fold[i], mass[i], chips[i]
            );
        }
    }
    Ok(())
}
