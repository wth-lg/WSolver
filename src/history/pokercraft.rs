//! English PokerCraft HD and RC cash exports. Dollar amounts use the same
//! USD cents as PokerStars. Require a single board and a complete summary.
//! Only the rake may deduct chips. See examples/pokercraft.txt.

use super::{
    Parsed, Player,
    parse::{Lines, cents},
};

pub(super) fn stakes(game: &str) -> Parsed<(&str, &str)> {
    let invalid = "expected PokerCraft dollar no-limit Hold’em cash stakes";
    let (amounts, tail) = game
        .strip_prefix("Hold'em No Limit (")
        .or_else(|| game.strip_prefix("NLH No Limit ("))
        .and_then(|s| s.split_once(')'))
        .ok_or(invalid)?;
    // A timestamp is optional. Don't swallow game modifiers or other currencies.
    if !tail.is_empty() {
        let pattern = " - 0000/00/00 00:00:00";
        if tail.len() != pattern.len()
            || !tail
                .bytes()
                .zip(pattern.bytes())
                .all(|(c, p)| c == p || (p == b'0' && c.is_ascii_digit()))
        {
            return Err("unsupported PokerCraft header after stakes");
        }
    }
    amounts.split_once('/').ok_or(invalid)
}

// Some exports list every player, with cards only for the recipient.
// Keep the original physical lines for errors and never infer hidden cards.
pub(super) fn deals(lines: &mut Lines<'_>, players: &mut [Player]) -> Parsed<Option<u8>> {
    let mut seen = [false; 11];
    let named_hero = players.iter().find(|p| p.name == "Hero").map(|p| p.seat);
    let mut hero = None;
    while let Some(deal) = lines.peek().strip_prefix("Dealt to ") {
        lines.next()?;
        let (name, cards) = match deal.rsplit_once(" [") {
            Some((name, cards)) => (
                name,
                Some(cards.strip_suffix(']').ok_or("invalid hole cards")?),
            ),
            None => (deal, None),
        };
        let player = players
            .iter_mut()
            .find(|p| p.name == name)
            .ok_or("unknown dealt player")?;
        let seat = player.seat as usize;
        if seen[seat] {
            return Err("duplicate deal for one seat");
        }
        seen[seat] = true;
        if let Some(cards) = cards {
            if hero.is_some() {
                return Err("multiple private hands in PokerCraft deal");
            }
            if named_hero.is_some_and(|seat| seat != player.seat) {
                return Err("dealt cards conflict with the Hero seat");
            }
            player.reveal(cards, lines)?;
            hero = Some(player.seat);
        }
    }
    Ok(hero)
}

// Hand descriptions are free text in the shared grammar. They cannot
// introduce another payment or a pipe-separated field here.
pub(super) fn check_description(label: &str) -> Parsed<()> {
    if label.contains(['$', '|']) {
        return Err("unexpected payment or field in hand description");
    }
    Ok(())
}

pub(super) fn rake(text: &str) -> Parsed<i64> {
    let mut fields = text.split(" | ");
    let rake = cents(fields.next().unwrap_or_default())?;
    let mut seen = [false; 4];
    for field in fields {
        let (name, amount) = field.split_once(' ').ok_or("invalid PokerCraft fee")?;
        let index = ["Jackpot", "Bingo", "Fortune", "Tax"]
            .iter()
            .position(|&fee| fee == name)
            .ok_or("unknown PokerCraft fee")?;
        if seen[index] {
            return Err("duplicate PokerCraft fee");
        }
        seen[index] = true;
        if cents(amount)? != 0 {
            return Err("PokerCraft fees beyond rake must be zero");
        }
    }
    Ok(rake)
}

#[test]
fn preserves_the_prefix_and_isolates_a_fee_error() {
    use super::{Outcome, replay};
    let hand = include_str!("../../examples/pokercraft.txt");
    let bad = hand.replace("Jackpot $0", "Jackpot $0.01");
    let rush = hand.replace("HD900", "RC900").replace("Hold'em", "NLH");
    let records = replay(&format!("{bad}{rush}"));
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].id.as_deref(), Some("HD9000000103"));
    assert!(matches!(
        records[0].outcome,
        Outcome::Error {
            line_number: 27,
            ..
        }
    ));
    assert_eq!(records[1].id.as_deref(), Some("RC9000000103"));
    let Outcome::Replayed { hand } = &records[1].outcome else {
        panic!("expected Rush cash replay")
    };
    assert_eq!(
        (hand.hero, hand.hero_net, hand.total_pot, hand.rake),
        (Some(4), Some(54), 120, 6)
    );
}
