//! ACR raises give a debit and a total. Stars and PokerCraft give a raise-by and a total.
use super::super::{
    parse::{Lines, Site, cents},
    pokercraft,
};
use super::{Parsed, Play, Player, Raise, Source, Street, Wager};

fn amount(s: &str) -> Parsed<u32> {
    u32::try_from(cents(s)?).map_err(|_| "amount too large")
}

fn raise(s: &str, paid: i64, site: Site) -> Parsed<Raise> {
    let (by, to) = s.split_once(" to ").ok_or("expected raise to")?;
    let by = amount(by)?;
    let debit = u32::try_from(cents(to)? - paid).map_err(|_| "invalid raise size")?;
    if site == Site::Acr {
        // ACR prints the new money paid, including any call due.
        if by != debit {
            return Err("ACR raise payment disagrees with the street total");
        }
        return Ok(Raise { debit, by: None });
    }
    Ok(Raise {
        debit,
        by: Some(by),
    })
}

impl Source for Lines<'_> {
    fn wager(&mut self, actor: &Player, paid: i64) -> Parsed<Play> {
        let acr = self.site == Site::Acr;
        let action = self
            .next()?
            .strip_prefix(&actor.name)
            .and_then(|s| s.strip_prefix(if acr { " " } else { ": " }))
            .ok_or("expected action from next seat")?;
        let (action, all_in) = match action.strip_suffix(" and is all-in") {
            Some(text) => (text, Some(true)),
            None => (action, None),
        };
        let blind = if acr { "posts the " } else { "posts " };
        let post = action.strip_prefix(blind);
        let wager = if let Some(s) = post.and_then(|s| s.strip_prefix("small blind ")) {
            Wager::SmallBlind(amount(s))
        } else if let Some(s) = post.and_then(|s| s.strip_prefix("big blind ")) {
            Wager::BigBlind(amount(s))
        } else {
            match action.split_once(' ') {
                None if action == "folds" => Wager::Fold,
                None if action == "checks" => Wager::Check,
                Some(("calls", s)) => Wager::Call(amount(s)),
                Some(("bets", s)) => Wager::Bet(amount(s)),
                Some(("raises", s)) => Wager::Raise(raise(s, paid, self.site)),
                _ => Wager::Unsupported,
            }
        };
        Ok(Play {
            seat: actor.seat,
            wager,
            all_in,
        })
    }

    fn hole_cards(&mut self, players: &mut [Player]) -> Parsed<Option<u8>> {
        if self.next()? != "*** HOLE CARDS ***" {
            return Err("expected hole cards after blinds");
        }
        if self.site == Site::PokerCraft {
            return pokercraft::deals(self, players);
        }
        let Some(deal) = self.peek().strip_prefix("Dealt to ") else {
            if self.site == Site::Acr {
                return Err("expected ACR hero cards");
            }
            return Ok(None);
        };
        self.next()?;
        let (name, cards) = deal.rsplit_once(" [").ok_or("invalid deal")?;
        let player = players
            .iter_mut()
            .find(|p| p.name == name)
            .ok_or("unknown hero")?;
        player.reveal(cards.strip_suffix(']').ok_or("invalid hole cards")?, self)?;
        Ok(Some(player.seat))
    }

    fn board(&mut self, street: Street, board: &mut Vec<String>, pot: i64) -> Parsed<()> {
        self.deal(street, board)?;
        if self.site == Site::Acr {
            super::super::acr::snapshot(self, pot)?;
        }
        Ok(())
    }

    fn refund(&mut self, player: &Player, amount: i64) -> Parsed<()> {
        let (value, name) = self
            .next()?
            .strip_prefix("Uncalled bet (")
            .and_then(|s| s.split_once(") returned to "))
            .ok_or("missing uncalled bet return")?;
        if name != player.name || cents(value)? != amount {
            return Err("incorrect uncalled bet return");
        }
        Ok(())
    }

    fn called_all_in(&mut self) -> Parsed<()> {
        if !self.peek().starts_with("*** ") {
            self.next()?;
            return Err("only a board or showdown may follow a called all-in");
        }
        Ok(())
    }

    fn showdown(&mut self) -> Parsed<()> {
        let showdown = match self.site {
            Site::Stars | Site::Acr => "*** SHOW DOWN ***",
            Site::PokerCraft => "*** SHOWDOWN ***",
        };
        if self.next()? != showdown {
            return Err("expected showdown after river");
        }
        Ok(())
    }
}
