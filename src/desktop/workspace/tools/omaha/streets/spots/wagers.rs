use wsolver::pot_limit::{Action, Game, Kind, Street, Tree};

/// A percentage can become legal only after the pot grows. Check every
/// requested price but accept it as soon as one line can play it.
pub(super) fn check(game: &Game, tree: &Tree, blinds: bool) -> Result<(), String> {
    for (street, round) in [
        (Street::Flop, &game.flop),
        (Street::Turn, &game.turn),
        (Street::River, &game.river),
    ] {
        let offered = |seat: Option<usize>, pct| {
            (0..tree.node_count()).any(|id| {
                let node = tree.node(id).unwrap();
                let Kind::Decision(who) = node.kind() else {
                    return false;
                };
                if node.street() != street {
                    return false;
                }
                match seat {
                    Some(player) => {
                        who == player && matches!(node.wager(pct), Some(Action::Bet(_)))
                    }
                    None => matches!(node.wager(pct), Some(Action::RaiseTo(_))),
                }
            })
        };
        for (seat, menu) in round.open.iter().enumerate() {
            for &pct in &menu.percent {
                if offered(Some(seat), pct) {
                    continue;
                }
                let who = ["OOP", "IP"][seat];
                if menu.percent.len() > 1 {
                    return Err(format!(
                        "{street:?} {who} bet of {pct}% is never legal. Increase that size or remove it."
                    ));
                }
                if blinds {
                    return Err(format!(
                        "No legal {street:?} {who} bet. Minimum {} chips unless all-in. Increase the size or enter 0.",
                        game.min_bet
                    ));
                }
                return Err(format!(
                    "{street:?} {who} bets round to zero on every line. Increase the size or enter 0."
                ));
            }
        }
        // The editor uses a single raise menu shared by both players.
        let raises = &round.raise[0].percent;
        if round.max_raises > 0 {
            for &pct in raises {
                if offered(None, pct) {
                    continue;
                }
                if raises.len() > 1 {
                    return Err(format!(
                        "{street:?} raise of {pct}% is never legal. Increase that size or remove it."
                    ));
                }
                return Err(format!(
                    "No legal raise on the {street:?}. Check the stacks and minimum raise, or enter 0."
                ));
            }
        }
    }
    Ok(())
}
