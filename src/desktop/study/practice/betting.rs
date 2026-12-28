//! Practice follows the solved game, including after a saved decision is reopened.
use super::*;
use chop_solver::spot::Menu;
use wsolver::navigation::Next;

pub(super) fn rules(study: &Study, index: usize) -> String {
    if explain::call_price(study, index).is_some_and(|price| price.ends_betting) {
        return "Calling ends the betting".into();
    }

    let tree = study.solved.tree();
    let mut rules = String::new();
    // A forced first check alone doesn't rule out an IP bet.
    if let [check] = tree.decisions()[index].choices.as_slice()
        && check.action.kind == Kind::Check
    {
        match check.next {
            Next::Decision(ip) if tree.decisions()[ip].choices.len() > 1 => {
                rules.push_str("IP can bet after your check")
            }
            Next::Showdown => return "Check to showdown".into(),
            _ => rules.push_str("This street checks through"),
        }
    }
    if study.board.len() == 5 {
        return rules;
    }
    if !rules.is_empty() {
        rules.push_str(". ");
    }

    let spot = tree.spot();
    let river = bets(&spot.river, spot.river_ip.as_ref());
    if study.board.len() == 3
        && let Some(turn) = &spot.turn
    {
        let turn = bets(turn, spot.turn_ip.as_ref());
        if turn == river {
            match turn {
                None => rules.push_str("Turn and river check through"),
                Some(note) => rules.push_str(&format!("Turn and river {note}")),
            }
            return rules;
        }
        rules.push_str(&format!("Turn {}. ", turn.unwrap_or("checks through")));
    }
    rules.push_str(&format!("River {}", river.unwrap_or("checks through")));
    rules
}

// Only configured opening sizes count. Raises alone can't start the betting.
// IP inherits the base menu unless explicitly overridden.
fn bets(oop: &Menu, ip: Option<&Menu>) -> Option<&'static str> {
    let other = |m: &Menu| m.allin || m.bet_geometric || !m.bet_chips.is_empty();
    if !other(oop)
        && oop
            .donk
            .as_ref()
            .is_some_and(|d| d.is_empty() != oop.bet.is_empty())
    {
        return Some("bets depend on the line");
    }
    let opens = |m: &Menu| other(m) || !m.bet.is_empty();
    match (opens(oop), opens(ip.unwrap_or(oop))) {
        (false, false) => None,
        (true, false) => Some("bets for OOP only"),
        (false, true) => Some("bets for IP only"),
        (true, true) => Some("bets for both seats"),
    }
}
