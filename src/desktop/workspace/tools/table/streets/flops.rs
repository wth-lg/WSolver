use super::{Card, Scenario, Street, Tree, card_name, percent};
use chop_solver::cards::parse_board;
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Game,
    deals::streets::{estimate, exact},
    streets::Postflop,
};

pub(super) struct Flop {
    pub cards: [Card; 3],
    pub key: [Card; 3],
    pub name: String,
}

pub(super) struct Chance {
    pub before: String,
    pub now: String,
    pub available: bool,
}

pub(super) fn build(
    game: &Game,
    post: &Postflop,
    ranges: &[String],
    text: &str,
    threads: usize,
    cancel: &AtomicBool,
) -> Result<(Tree, Vec<Scenario>, Vec<Flop>), String> {
    if text.len() > 128 || text.split(',').count() > 3 {
        return Err("Use 1–3 flops in up to 128 characters, like 7c6d2h, KhTd4d:2.".into());
    }
    let mut flops = Vec::new();
    let mut boards = Vec::new();
    for item in text.split(',') {
        let (board, weight) = item.split_once(':').unwrap_or((item, "1"));
        let cards: [Card; 3] = parse_board(board.trim())
            .ok()
            .and_then(|c| c.try_into().ok())
            .ok_or("Give each flop three distinct cards, like 7c6d2h. Use commas between flops.")?;
        let weight = weight
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.)
            .ok_or("Give each flop a positive weight, like 7c6d2h:2, or leave the weight out.")?;
        let mut key = cards;
        key.sort_unstable();
        flops.push(Flop {
            cards,
            key,
            name: cards.map(card_name).join(""),
        });
        boards.push((board.trim(), weight));
    }
    let ranges = ranges.iter().map(String::as_str).collect::<Vec<_>>();
    let count = estimate(&ranges, &boards)?.candidates;
    // Include even blocked tuples before enumeration. Each displayed step
    // retains one f64 per deal for Back, at most 256 KiB at this limit.
    if count > 32768 {
        return Err(format!(
            "{count} possible deals exceed 32,768 before blockers. Use fewer flops or exact hands like AsAd instead of AA."
        ));
    }
    let tree = Tree::new(game, post, 5000)?;
    let deals = exact(&ranges, &boards, threads, cancel)
        .map_err(|e| format!("{e} Check for cards shared between hands or flops."))?
        .ok_or("Stopped")?;
    Ok((tree, deals, flops))
}

// Match the dealer's sorted key, keeping the user's order on screen.
// Sum each world's chance once, including hands that already folded.
pub(super) fn chances(flops: &[Flop], deals: &[Scenario], mass: &[f64]) -> Vec<Chance> {
    let mut prior = [0.; 3];
    let mut line = [0.; 3];
    for (s, &p) in deals.iter().zip(mass) {
        let i = flops
            .iter()
            .position(|f| f.key == s.board(Street::Flop))
            .unwrap();
        prior[i] += s.probability;
        line[i] += p;
    }
    let display = |weights: [f64; 3], i: usize| {
        let total = weights.iter().sum::<f64>();
        if total == 0. {
            "—".into()
        } else if weights[i] == 0. {
            "0%".into()
        } else if weights[i] >= total && weights.iter().filter(|&&v| v > 0.).count() > 1 {
            ">99.99%".into()
        } else if weights[i] / total == 0. {
            "<0.01%".into()
        } else {
            percent(weights[i] / total, false)
        }
    };
    (0..flops.len())
        .map(|i| Chance {
            before: display(prior, i),
            now: display(line, i),
            available: line[i] > 0.,
        })
        .collect()
}
