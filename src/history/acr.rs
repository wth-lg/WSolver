//! English ACR cash hands. All table amounts are in USD cents.
mod showdown;
use super::{
    Disclosure, Hand, Kind, Parsed, Played, Street,
    parse::{Lines, cents, seat_line},
};

pub(super) fn timestamp(game: &str) -> Option<Played> {
    let (_, stamp) = game.rsplit_once(" - ")?;
    let (date, time) = stamp.strip_suffix(" UTC")?.split_once(' ')?;
    if date.as_bytes().get(4) != Some(&b'/')
        || date.as_bytes().get(7) != Some(&b'/')
        || time.len() != 8
        || time.as_bytes()[2] != b':'
        || time.as_bytes()[5] != b':'
    {
        return None;
    }
    Played::timestamp(stamp)
}

pub(super) fn stakes(game: &str) -> Parsed<(&str, &str)> {
    let (stakes, _) = game
        .strip_prefix("Holdem(No Limit) - ")
        .and_then(|r| r.split_once(" - "))
        .ok_or("expected an ACR no-limit Hold’em cash hand")?;
    let (sb, bb) = stakes.split_once('/').ok_or("expected two ACR blinds")?;
    if timestamp(game).is_none() || game.matches(" - ").count() != 2 {
        return Err("expected an ACR UTC hand date and time");
    }
    Ok((sb, bb))
}

pub(super) fn inactive(line: &str) -> Option<&str> {
    line.strip_suffix(" sits out")
        .or_else(|| line.strip_suffix(" waits for big blind"))
}

pub(super) fn table(line: &str) -> Parsed<(&str, &str)> {
    let (label, _) = line
        .rsplit_once("-max Seat #")
        .ok_or("expected an ACR cash table")?;
    let (name, _) = label.rsplit_once(' ').ok_or("missing ACR table name")?;
    Ok((name, &line[name.len() + 1..]))
}

// Main pot lines are cumulative displays, never another contribution.
// Their Rake can include the jackpot charge itemized in the footer.
pub(super) fn snapshot(lines: &mut Lines<'_>, gross: i64) -> Parsed<()> {
    if !lines.peek().starts_with("Main pot $") {
        return Ok(());
    }
    let (net, fee) = lines
        .next()?
        .strip_prefix("Main pot ")
        .and_then(|s| s.split_once(" | Rake "))
        .ok_or("expected ACR street pot and fees")?;
    let (net, fee) = (cents(net)?, cents(fee)?);
    if net == 0 || net + fee != gross || fee < lines.running_fees {
        return Err("ACR street pot or fees disagree with the ledger");
    }
    lines.running_fees = fee;
    Ok(())
}

fn summary(hand: &mut Hand, lines: &mut Lines<'_>) -> Parsed<i64> {
    let board = &hand.streets.last().ok_or("missing ACR deal")?.board;
    let total = lines
        .next()?
        .strip_prefix("Total pot ")
        .ok_or("missing ACR total pot")?;
    let pot = if let Some((net, costs)) = total.split_once(" | Rake ") {
        let (rake, jackpot) = match costs.split_once(" | JP Fee ") {
            Some((r, j)) => (cents(r)?, cents(j)?),
            None => (cents(costs)?, 0),
        };
        hand.rake = rake;
        hand.jackpot_fee = jackpot;
        cents(net)?
    } else if board.is_empty() {
        cents(total)?
    } else {
        return Err("expected explicit rake on an ACR postflop hand");
    };
    let fees = hand.rake + hand.jackpot_fee;
    if board.is_empty() && fees > 0 {
        return Err("expected no rake on an ACR preflop fold-out");
    }
    if pot == 0 || pot != hand.net_pot() || fees < lines.running_fees {
        return Err("ACR net pot or fees disagree with payments and returns");
    }
    if !board.is_empty() && lines.next()? != format!("Board [{}]", board.join(" ")) {
        return Err("ACR summary board mismatch");
    }
    Ok(pot)
}

pub(super) fn settle(hand: &mut Hand, lines: &mut Lines<'_>, shown: bool) -> Parsed<()> {
    let final_display = shown && lines.peek().starts_with("Main pot $");
    let collected = if shown {
        snapshot(lines, hand.total_pot)?;
        Some(showdown::collect(hand, lines)?)
    } else {
        let winner = hand
            .players
            .iter()
            .find(|p| p.folded_on.is_none())
            .ok_or("missing ACR winner")?;
        if lines.next()?.strip_prefix(&winner.name) != Some(" does not show") {
            return Err("expected the remaining player's ACR fold-out");
        }
        None
    };
    if lines.next()? != "*** SUMMARY ***" {
        return Err("expected ACR summary");
    }
    let pot = summary(hand, lines)?;
    if collected.is_some_and(|paid| paid != pot)
        || final_display && lines.running_fees != hand.rake + hand.jackpot_fee
    {
        return Err("ACR main pot payments or final fees disagree with the summary");
    }
    let board = &hand.streets.last().ok_or("missing ACR board")?.board;
    let [sb, bb, ..] = hand.streets[0].actions.as_slice() else {
        return Err("missing ACR blind actions");
    };
    debug_assert!(matches!(
        (&sb.kind, &bb.kind),
        (Kind::SmallBlind, Kind::BigBlind)
    ));
    let mut seen = [false; 11];
    for _ in 0..hand.players.len() {
        let (seat, desc) = seat_line(lines.next()?)?;
        let p = hand
            .players
            .iter_mut()
            .find(|p| p.seat == seat)
            .ok_or("unexpected ACR summary seat")?;
        if std::mem::replace(&mut seen[seat as usize], true) {
            return Err("duplicate ACR summary seat");
        }
        let mut desc = desc
            .strip_prefix(&p.name)
            .ok_or("ACR summary name mismatch")?;
        // Some exports omit roles. Verify every one that is printed.
        for (tag, who) in [
            (" (button)", hand.button),
            (" (small blind)", sb.seat),
            (" (big blind)", bb.seat),
        ] {
            if let Some(rest) = desc.strip_prefix(tag) {
                if who != seat {
                    return Err("wrong role in ACR summary");
                }
                desc = rest;
            }
        }
        if let Some(street) = p.folded_on {
            let expected = match street {
                Street::Preflop => " folded on the Pre-Flop",
                Street::Flop => " folded on the Flop",
                Street::Turn => " folded on the Turn",
                Street::River => " folded on the River",
            };
            if desc != expected
                && !(street == Street::Preflop
                    && p.invested == 0
                    && desc == " folded on the Pre-Flop and did not bet")
            {
                return Err("ACR summary disagrees with a fold");
            }
        } else if shown {
            showdown::confirm(p, desc, board, lines)?;
        } else {
            let value = desc
                .strip_prefix(" did not show and won ")
                .ok_or("missing ACR fold-out award")?;
            if cents(value)? != pot {
                return Err("ACR award does not match net pot");
            }
            p.collected = pot;
            p.disclosure = Disclosure::NotShown;
        }
    }
    if !lines.peek().is_empty() {
        lines.next()?;
        return Err("unexpected line after ACR summary");
    }
    Ok(())
}
