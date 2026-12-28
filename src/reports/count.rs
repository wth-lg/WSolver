use crate::navigation::{Next, Solved};
use chop_solver::{
    cards::{Card, parse_board},
    range::Combo,
};

pub(super) struct Deal {
    pub pot: f32,
    pub stack: f32,
    pub cards: Vec<(Card, f64)>,
}

// The last two reports include all previous own actions. Use the same f32
// reaches as Solved::next_spot, before removing any particular next card.
pub(super) fn distribution<T: AsRef<str>>(
    parent: &Solved,
    line: &[T],
    equity: bool,
) -> Result<Deal, String> {
    let tree = parent.tree();
    let board = parse_board(&tree.spot().board)?;
    let (last, prefix) = line.split_last().ok_or("select a completed betting line")?;
    let end = tree.decision(prefix)?;
    let Next::Deal { pot, stack } = end.choice(last.as_ref())?.next else {
        return Err("select a check-through or call with another betting street".into());
    };
    let reached = |path: &[T]| -> Result<Vec<Combo>, String> {
        let (action, prior) = path.split_last().ok_or("missing prior action")?;
        let node = tree.decision(prior)?;
        let col = node.choice(action.as_ref())?.column;
        let mut range = Vec::new();
        for c in &parent.solution().nodes[node.index].combos {
            let weight = c.reach * c.strategy[col];
            if weight > 0. {
                let cards = parse_board(&c.cards)?
                    .try_into()
                    .map_err(|_| "expected two hole cards")?;
                range.push(Combo { cards, weight });
            }
        }
        Ok(range)
    };
    let left = reached(prefix)?;
    let right = reached(line)?;
    let deck: Vec<Card> = (0..52).filter(|c| !board.contains(c)).collect();
    // Conservative upper bound across all child equity jobs, including
    // duplicate combos on the two sides. A turn child has 46 possible rivers
    // before opposing hole cards are removed.
    let bound = (left.len() + right.len()) * deck.len() * if board.len() == 3 { 46 } else { 1 };
    let limit = crate::equity::Options::default().max_evaluations;
    if equity && bound > limit {
        return Err(format!(
            "up to {bound} equity evaluations exceeds {limit}, narrow the ranges"
        ));
    }
    let pairs = || {
        left.iter().flat_map(|a| {
            right
                .iter()
                .filter(move |b| !a.overlaps(b))
                .map(move |b| (a, b))
        })
    };
    let weight = |a: &Combo, b: &Combo| f64::from(a.weight) * f64::from(b.weight);
    let mut mass = 0.;
    let mut blocked = [0.; 52];
    for (a, b) in pairs() {
        if a.weight * b.weight == 0. {
            return Err("joint reach too small for a native child spot".into());
        }
        let w = weight(a, b);
        mass += w;
        for c in a.cards.into_iter().chain(b.cards) {
            blocked[c as usize] += w;
        }
    }
    if mass == 0. {
        return Err("no compatible hands reach this line".into());
    }
    // Every pair has exactly four private cards. Near cancellation, count
    // compatible mass directly so even a rare card keeps its true weight.
    let denominator = mass * (deck.len() - 4) as f64;
    let mut cards = Vec::new();
    for card in deck {
        let mut live = mass - blocked[card as usize];
        if live < mass * 1e-6 {
            live = pairs()
                .filter(|(a, b)| !a.holds(card) && !b.holds(card))
                .map(|(a, b)| weight(a, b))
                .sum();
        }
        if live > 0. {
            cards.push((card, live / denominator));
        }
    }
    Ok(Deal { pot, stack, cards })
}
