//! ACR single-pot awards. Repeated summary entries confirm, never add to, a credit.
use super::{Hand, Lines, Parsed, cents};
use crate::history::{Disclosure, Player};
use chop_solver::{cards::parse_card, eval::evaluate};

pub(super) fn collect(hand: &mut Hand, lines: &mut Lines<'_>) -> Parsed<i64> {
    let board = &hand.streets.last().ok_or("missing ACR board")?.board;
    let mut paid = 0;
    while lines.peek() != "*** SUMMARY ***" {
        let event = lines.next()?;
        if let Some((name, detail)) = event.rsplit_once(" shows [") {
            let p = live(&mut hand.players, name)?;
            if p.disclosure != Disclosure::Unreported || paid > 0 {
                return Err("unexpected or repeated ACR show");
            }
            let (cards, label) = detail.split_once(']').ok_or("incomplete ACR show")?;
            p.reveal(cards, lines)?;
            if !label.is_empty() {
                let label = label
                    .strip_prefix(" (")
                    .and_then(|s| s.strip_suffix(')'))
                    .ok_or("unexpected text after ACR cards")?;
                description(label, p, board)?;
            }
            p.disclosure = Disclosure::Shown;
        } else if let Some((name, amount)) = event.rsplit_once(" collected ") {
            let p = live(&mut hand.players, name)?;
            let amount = cents(
                amount
                    .strip_suffix(" from main pot")
                    .ok_or("expected a single ACR main pot")?,
            )?;
            if amount == 0 || p.collected > 0 || p.disclosure != Disclosure::Shown {
                return Err("missing show, empty award or duplicate ACR payment");
            }
            p.collected = amount;
            paid += amount;
        } else {
            return Err("expected a shown hand or main pot award, no cashouts");
        }
    }
    if hand
        .players
        .iter()
        .any(|p| p.folded_on.is_none() && p.disclosure != Disclosure::Shown)
    {
        return Err("expected each remaining ACR player to show");
    }
    Ok(paid)
}

fn live<'a>(players: &'a mut [Player], name: &str) -> Parsed<&'a mut Player> {
    players
        .iter_mut()
        .find(|p| p.name == name && p.folded_on.is_none())
        .ok_or("expected a remaining ACR player")
}

pub(super) fn confirm(
    p: &mut Player,
    desc: &str,
    board: &[String],
    lines: &mut Lines<'_>,
) -> Parsed<()> {
    let (cards, rest) = desc
        .strip_prefix(" showed [")
        .and_then(|s| s.split_once("] and "))
        .ok_or("expected an ACR summary for shown cards")?;
    p.reveal(cards, lines)?;
    let (outcome, label) = rest
        .split_once(" with ")
        .map_or((rest, None), |(a, b)| (a, Some(b)));
    let amount = if outcome == "lost" {
        0
    } else {
        let value = outcome
            .strip_prefix("won ")
            .ok_or("expected the ACR result for shown cards")?;
        let won = cents(value)?;
        if won == 0 {
            return Err("expected a positive ACR award");
        }
        won
    };
    if amount != p.collected {
        return Err("ACR summary differs from the main pot award");
    }
    if let Some(label) = label {
        description(label, p, board)?;
    }
    Ok(())
}

// Ranks come from the actual cards, never from a human-readable description.
// When an export lists the best five, check that they belong to this
// player and achieve the best available rank.
fn description(text: &str, p: &Player, board: &[String]) -> Parsed<()> {
    let (words, shown) = text
        .split_once(" [")
        .map_or((text, None), |(a, b)| (a, Some(b)));
    if words.is_empty()
        || words.len() > 128
        || !words
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ,'-".contains(&b))
        || words.split([' ', ',', '-', '\'']).any(|word| {
            [
                "cash",
                "cashout",
                "cashes",
                "cashed",
                "paid",
                "won",
                "collected",
                "fee",
            ]
            .iter()
            .any(|s| s.eq_ignore_ascii_case(word))
        })
    {
        return Err("unexpected ACR hand description or additional transaction");
    }
    let Some(best) = shown else { return Ok(()) };
    let invalid = "ACR best five do not match the shown cards and board";
    let cards = p.cards.as_ref().ok_or(invalid)?;
    let mut seven = [0; 7];
    for (slot, card) in seven.iter_mut().zip(board.iter().chain(cards)) {
        *slot = parse_card(card).map_err(|_| invalid)?;
    }
    let mut five = [0; 5];
    let mut fields = best.strip_suffix(']').ok_or(invalid)?.split(' ');
    for i in 0..5 {
        let name = fields.next().ok_or(invalid)?;
        if name.len() != 2 || !name.is_ascii() {
            return Err(invalid);
        }
        let c = parse_card(name).map_err(|_| invalid)?;
        if !seven.contains(&c) || five[..i].contains(&c) {
            return Err(invalid);
        }
        five[i] = c;
    }
    if fields.next().is_some() || evaluate(&five) != evaluate(&seven) {
        return Err(invalid);
    }
    Ok(())
}
