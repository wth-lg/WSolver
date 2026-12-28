use super::{Card, Combo, mask, parse_board, parse_range};
use std::borrow::Cow;

/// Suit symbols and a written ten are common in pasted examples. Leave
/// frequencies such as 0.10 and 1e-10 unchanged.
pub(super) fn cards(text: &str) -> Cow<'_, str> {
    if text.is_ascii() && !text.contains("10") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut weight = false;
    while let Some(c) = chars.next() {
        match c {
            ':' => weight = true,
            ',' => weight = false,
            _ => {}
        }
        out.push(match c {
            '♣' => 'c',
            '♦' => 'd',
            '♥' => 'h',
            '♠' => 's',
            '\u{fe0e}' | '\u{fe0f}' => continue,
            '1' if !weight && chars.peek() == Some(&'0') => {
                chars.next();
                'T'
            }
            _ => c,
        });
    }
    Cow::Owned(out)
}

pub(super) fn live(text: &str, dead: u64, blocked: &mut Vec<Combo>) -> Result<Vec<Combo>, String> {
    let raw = cards(text);
    let text = raw.trim();
    if !text.contains('*') {
        let mut hands = parse_range(text)?;
        hands.retain(|h| {
            if mask(&h.cards) & dead == 0 {
                true
            } else {
                blocked.push(*h);
                false
            }
        });
        return Ok(hands);
    }
    let hint = "Use * alone or put up to three cards before it, like AcAd*.";
    let prefix = text
        .strip_suffix('*')
        .filter(|t| !t.contains([',', ':', '*']))
        .ok_or(hint)?;
    let fixed = parse_board(prefix)?;
    if fixed.len() > 3 {
        return Err(hint.into());
    }
    let used = mask(&fixed);
    if used & dead != 0 {
        return Err("A required card is on the board.".into());
    }
    let deck: Vec<Card> = (0..52).filter(|&c| (used | dead) & (1 << c) == 0).collect();
    let mut hand = [0; 4];
    hand[..fixed.len()].copy_from_slice(&fixed);
    let mut out = Vec::with_capacity([178365, 15180, 990, 44][fixed.len()]);
    fill(&deck, hand, fixed.len(), &mut out);
    Ok(out)
}

// Fill the free slots without replacement in one order only.
fn fill(deck: &[Card], mut cards: [Card; 4], i: usize, out: &mut Vec<Combo>) {
    if i == 4 {
        cards.sort_unstable_by(|a, b| b.cmp(a));
        out.push(Combo { cards, weight: 1. });
        return;
    }
    for (j, &card) in deck.iter().enumerate() {
        cards[i] = card;
        fill(&deck[j + 1..], cards, i + 1, out);
    }
}
