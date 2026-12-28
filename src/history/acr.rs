//! English ACR cash hands. All table amounts are in USD cents.
use super::{
    Disclosure, Hand, Kind, Parsed, Played,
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

pub(super) fn table(line: &str) -> Parsed<(&str, &str)> {
    let (label, _) = line
        .rsplit_once("-max Seat #")
        .ok_or("expected an ACR cash table")?;
    let (name, _) = label.rsplit_once(' ').ok_or("missing ACR table name")?;
    Ok((name, &line[name.len() + 1..]))
}

pub(super) fn settle(hand: &mut Hand, lines: &mut Lines<'_>) -> Parsed<()> {
    let winner = hand
        .players
        .iter()
        .find(|p| p.folded_on.is_none())
        .ok_or("missing ACR winner")?;
    if lines.next()?.strip_prefix(&winner.name) != Some(" does not show")
        || lines.next()? != "*** SUMMARY ***"
    {
        return Err("expected the remaining player's ACR fold-out and summary");
    }
    let total = lines
        .next()?
        .strip_prefix("Total pot ")
        .ok_or("missing ACR total pot")?;
    let pot = match total.split_once(" | Rake ") {
        Some((pot, rake)) if cents(rake)? == 0 => cents(pot)?,
        None => cents(total)?,
        _ => return Err("expected no rake on an ACR preflop fold-out"),
    };
    if pot != hand.net_pot() {
        return Err("ACR net pot disagrees with payments and returns");
    }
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
        if p.folded_on.is_some() {
            if desc != " folded on the Pre-Flop"
                && !(p.invested == 0 && desc == " folded on the Pre-Flop and did not bet")
            {
                return Err("ACR summary disagrees with a fold");
            }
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
