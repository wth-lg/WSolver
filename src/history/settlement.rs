use super::{Awards, Disclosure, Hand, Parsed, Showdown};
use chop_solver::{cards::parse_card, eval::evaluate};

/// Check a single pot after refunds, rake, collections and disclosures reconcile.
pub(super) fn showdown(hand: &Hand, rule: Awards) -> Parsed<Showdown> {
    let live = hand.players.iter().filter(|p| p.folded_on.is_none());
    // A private deal or a known muck can supply cards without a public show.
    if live.clone().any(|p| p.disclosure != Disclosure::Shown) {
        return Ok(Showdown::Incomplete);
    }

    let board = hand.streets.last().map(|s| s.board.as_slice());
    let Some([a, b, c, d, e]) = board else {
        return Err("showdown needs a complete board");
    };
    let card = |s: &str| parse_card(s).map_err(|_| "invalid card");
    let mut cards = [card(a)?, card(b)?, card(c)?, card(d)?, card(e)?, 0, 0];
    let mut awards = Vec::new();
    for player in live {
        let [x, y] = player.cards.as_ref().ok_or("missing shown cards")?;
        cards[5] = card(x)?;
        cards[6] = card(y)?;
        awards.push((evaluate(&cards), player.collected));
    }

    if matches!(rule, Awards::BeforeShownCheck) {
        return Ok(Showdown::AllShown);
    }
    let best = awards
        .iter()
        .map(|&(rank, _)| rank)
        .max()
        .ok_or("no live hands")?;
    if awards.iter().any(|&(rank, paid)| rank != best && paid != 0) {
        return Err("a weaker shown hand collected chips");
    }
    // The totals already balance. Include unpaid winners and allow any odd-cent order.
    let mut winners = awards
        .iter()
        .filter_map(|&(rank, paid)| (rank == best).then_some(paid));
    let least = winners.clone().min().unwrap();
    if winners.any(|paid| paid - least > 1) {
        return Err("tied winners must split the net pot within one cent");
    }
    Ok(Showdown::AllShown)
}
