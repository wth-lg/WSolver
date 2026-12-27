use chop_solver::{cards::Card, eval::evaluate};
use std::cmp::Ordering;
use wsolver::{
    equity::Outcome,
    navigation::{
        Solved,
        distribution::{Distribution, Hand},
    },
};

pub(super) struct Odds {
    pub hands: usize,
    pub outcome: Outcome,
}

// The board is already excluded. Fixing hero leaves only the opponent's
// own reach among compatible hands. Marginals would count blockers twice.
pub(super) fn compatible<'a>(
    deals: &'a Distribution<'_>,
    hero: [Card; 2],
) -> impl Iterator<Item = &'a Hand> {
    deals.hands[1 - deals.decision.player]
        .iter()
        .filter(move |other| other.reach > 0. && !hero.iter().any(|&c| other.combo.holds(c)))
}

pub(super) fn calculate(
    solved: &Solved,
    index: usize,
    board: &[Card],
    hero: [Card; 2],
    cancelled: impl Fn() -> bool,
) -> Result<Odds, String> {
    let deals = solved
        .distribution(index)?
        .ok_or("No hands reach this decision.")?;
    let mut cards = [0; 7];
    cards[..board.len()].copy_from_slice(board);
    let mut hands = 0;
    let mut total = Outcome::default();
    for other in compatible(&deals, hero) {
        if cancelled() {
            return Err("Closed".into());
        }
        hands += 1;
        let mut tally = Outcome::default();
        runouts(
            &mut cards,
            board.len(),
            0,
            hero,
            other.combo.cards,
            &mut tally,
        );
        total.win += other.reach * tally.win;
        total.tie += other.reach * tally.tie;
        total.loss += other.reach * tally.loss;
    }
    // Every private deal has the same number of legal board completions.
    let mass = total.win + total.tie + total.loss;
    if mass <= 0. || !mass.is_finite() {
        return Err("No compatible opponent hands at this decision.".into());
    }
    Ok(Odds {
        hands,
        outcome: Outcome {
            win: total.win / mass,
            tie: total.tie / mass,
            loss: total.loss / mass,
        },
    })
}

// At most two cards to come. Increasing card IDs visit each pair once.
fn runouts(
    cards: &mut [Card; 7],
    len: usize,
    first: Card,
    hero: [Card; 2],
    other: [Card; 2],
    tally: &mut Outcome,
) {
    if len == 5 {
        cards[5..].copy_from_slice(&hero);
        let rank = evaluate(cards);
        cards[5..].copy_from_slice(&other);
        match rank.cmp(&evaluate(cards)) {
            Ordering::Greater => tally.win += 1.,
            Ordering::Equal => tally.tie += 1.,
            Ordering::Less => tally.loss += 1.,
        }
    } else {
        for c in first..52 {
            if !cards[..len].contains(&c) && !hero.contains(&c) && !other.contains(&c) {
                cards[len] = c;
                runouts(cards, len + 1, c + 1, hero, other, tally);
            }
        }
    }
}
