//! One editable starting weight per physical hand, including hands that
//! would be blocked on a particular board. No strategy probabilities.
use super::{Card, Combo, parse_range};
use crate::table::{
    deals::sample::FULL_RANGE,
    heads_up::{CLASSES, class_index},
};
use chop_solver::{
    cards::{card_name, rank_char},
    equity::{COMBOS, combo_cards, combo_index},
};

pub const MAX_BYTES: usize = 16_384;
pub type Weights = [f32; COMBOS];

pub(super) fn parse(text: &str, board: &[Card]) -> Result<Vec<Combo>, String> {
    let (first, rest) = text.split_at(text.find(',').unwrap_or(text.len()));
    if first.trim().eq_ignore_ascii_case("all") {
        parse_range(&format!("{FULL_RANGE}{rest}"), board)
    } else {
        parse_range(text, board)
    }
}

/// Indexed by the same combo IDs as [class_index]. An empty draft is valid
/// here, though a game needs at least one joint deal after card removal.
pub fn read(text: &str) -> Result<Weights, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("Use at most {MAX_BYTES} bytes per range."));
    }
    let mut weights = [0.; COMBOS];
    for hand in parse(text, &[])? {
        let [a, b] = hand.cards;
        weights[combo_index(a, b)] = hand.weight;
    }
    Ok(weights)
}

fn label(i: usize) -> String {
    let (row, col) = ((i / 13) as u8, (i % 13) as u8);
    let first = rank_char(12 - row.min(col));
    let last = rank_char(12 - row.max(col));
    let kind = match row.cmp(&col) {
        std::cmp::Ordering::Equal => "",
        std::cmp::Ordering::Less => "s",
        std::cmp::Ordering::Greater => "o",
    };
    format!("{first}{last}{kind}")
}

fn suffix(weight: f32) -> String {
    if weight == 1. {
        String::new()
    } else {
        let plain = weight.to_string();
        let sci = format!("{weight:e}");
        format!(":{}", if sci.len() < plain.len() { sci } else { plain })
    }
}

struct Entry {
    weight: f32,
    name: String,
    suffix: String,
}

fn cell(out: &mut String, i: usize, group: &[Entry], base: f32) {
    let wide = label(i);
    let cost = |w| {
        group
            .iter()
            .filter(|e| e.weight != w)
            .map(|e| 1 + e.name.len() + e.suffix.len())
            .sum::<usize>()
    };
    // One class token can set a common weight, followed by suit exceptions.
    let mut best = cost(base);
    let mut chosen = base;
    for (p, e) in group.iter().enumerate() {
        if e.weight == base || group[..p].iter().any(|x| x.weight == e.weight) {
            continue;
        }
        let size = 1 + wide.len() + e.suffix.len() + cost(e.weight);
        if size < best {
            best = size;
            chosen = e.weight;
        }
    }
    if chosen != base {
        out.push(',');
        out.push_str(&wide);
        out.push_str(&suffix(chosen));
    }
    for e in group.iter().filter(|e| e.weight != chosen) {
        out.push(',');
        out.push_str(&e.name);
        out.push_str(&e.suffix);
    }
}

/// Choose between listing hands and overriding a full range. Reject an
/// oversized result rather than dropping precision or clipping the text.
pub fn write(weights: &Weights) -> Result<String, String> {
    let mut groups: [Vec<Entry>; CLASSES] = std::array::from_fn(|_| Vec::new());
    for (id, &weight) in weights.iter().enumerate() {
        if !(0.0..=1.0).contains(&weight) {
            return Err("Use weights between 0 and 1.".into());
        }
        let [a, b] = combo_cards(id);
        groups[class_index(id).unwrap()].push(Entry {
            weight,
            name: card_name(a) + &card_name(b),
            suffix: suffix(weight),
        });
    }
    let mut full = String::from("all");
    let mut sparse = String::new();
    for (i, group) in groups.iter().enumerate() {
        cell(&mut full, i, group, 1.);
        cell(&mut sparse, i, group, 0.);
    }
    if !sparse.is_empty() {
        sparse.remove(0);
    }
    let text = if full.len() < sparse.len() {
        full
    } else {
        sparse
    };
    if text.len() > MAX_BYTES {
        return Err(format!(
            "This range needs {} bytes. Use more whole classes to fit {MAX_BYTES} bytes.",
            text.len()
        ));
    }
    Ok(text)
}
