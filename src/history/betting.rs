use super::parse::{Lines, cents};
use super::{Action, Frame, Hand, Kind, Parsed, Player, Street};

impl Hand {
    pub(super) fn play(&mut self, lines: &mut Lines<'_>) -> Parsed<()> {
        let mut board = Vec::new();
        let button = self
            .players
            .iter()
            .position(|p| p.seat == self.button)
            .ok_or("button seat is empty")?;
        let mut active = self.players.len();
        for street in [Street::Preflop, Street::Flop, Street::Turn, Street::River] {
            if street != Street::Preflop {
                lines.deal(street, &mut board)?;
            }
            let mut frame = Frame {
                street,
                board: board.clone(),
                pot_start: self.total_pot,
                actions: Vec::new(),
                pot_end: self.total_pot,
            };
            let mut round = Round {
                players: &mut self.players,
                paid: [0; 10],
                cursor: button,
                frame: &mut frame,
            };
            if street == Street::Preflop {
                if active > 2 {
                    round.advance();
                }
                round.blind(lines.next()?, Kind::SmallBlind, self.small_blind)?;
                round.blind(lines.next()?, Kind::BigBlind, self.big_blind)?;
                if lines.next()? != "*** HOLE CARDS ***" {
                    return Err("expected hole cards after blinds");
                }
                if let Some(deal) = lines.peek().strip_prefix("Dealt to ") {
                    lines.next()?;
                    let (name, cards) = deal.rsplit_once(" [").ok_or("invalid deal")?;
                    let player = round
                        .players
                        .iter_mut()
                        .find(|p| p.name == name)
                        .ok_or("unknown hero")?;
                    player.reveal(cards.strip_suffix(']').ok_or("invalid hole cards")?, lines)?;
                    self.hero = Some(player.seat);
                }
            } else {
                round.advance();
            }
            let mut highest = *round.paid.iter().max().unwrap();
            let mut min_raise = self.big_blind;
            // Everyone gets a turn, including the big blind. A bet or raise
            // reopens action for every other remaining player.
            let mut pending = active;
            while pending > 0 && active > 1 {
                let action = round.action(lines.next()?)?;
                let paid = round.paid[round.cursor];
                let price = highest - paid;
                pending -= 1;
                let (kind, amount) = match action.split_once(' ') {
                    None if action == "folds" => {
                        round.players[round.cursor].folded_on = Some(street);
                        active -= 1;
                        (Kind::Fold, 0)
                    }
                    None if action == "checks" && price == 0 => (Kind::Check, 0),
                    Some(("calls", amount)) if price > 0 && cents(amount)? == price => {
                        (Kind::Call, price)
                    }
                    Some(("bets", amount)) if highest == 0 => {
                        highest = cents(amount)?;
                        if highest < min_raise {
                            return Err("bet below the big blind");
                        }
                        min_raise = highest;
                        pending = active - 1;
                        (Kind::Bet, highest)
                    }
                    Some(("raises", amount)) if highest > 0 => {
                        let (by, to) = amount.split_once(" to ").ok_or("expected raise to")?;
                        let (by, to) = (cents(by)?, cents(to)?);
                        if by < min_raise || highest + by != to {
                            return Err("invalid raise size");
                        }
                        min_raise = by;
                        highest = to;
                        pending = active - 1;
                        (Kind::Raise { to }, to - paid)
                    }
                    _ => return Err("unsupported action or incorrect price"),
                };
                round.record(kind, amount, Some(price))?;
                round.advance();
            }
            if active == 1 {
                round.refund(lines)?;
            }
            self.total_pot = frame.pot_end;
            self.streets.push(frame);
            if active == 1 {
                return Ok(());
            }
        }
        if lines.next()? != "*** SHOW DOWN ***" {
            return Err("expected showdown after river");
        }
        Ok(())
    }
}

struct Round<'a> {
    players: &'a mut [Player],
    paid: [i64; 10],
    cursor: usize,
    frame: &'a mut Frame,
}

impl Round<'_> {
    fn advance(&mut self) {
        loop {
            self.cursor = (self.cursor + 1) % self.players.len();
            if self.players[self.cursor].folded_on.is_none() {
                break;
            }
        }
    }

    fn action<'a>(&self, line: &'a str) -> Parsed<&'a str> {
        if line.ends_with(" and is all-in") {
            return Err("all-ins are unsupported");
        }
        line.strip_prefix(&self.players[self.cursor].name)
            .and_then(|s| s.strip_prefix(": "))
            .ok_or("expected action from next seat")
    }

    fn blind(&mut self, line: &str, kind: Kind, amount: i64) -> Parsed<()> {
        let prefix = if matches!(kind, Kind::SmallBlind) {
            "posts small blind "
        } else {
            "posts big blind "
        };
        if cents(
            self.action(line)?
                .strip_prefix(prefix)
                .ok_or("expected blind")?,
        )? != amount
        {
            return Err("blind differs from stakes");
        }
        self.record(kind, amount, None)?;
        self.advance();
        Ok(())
    }

    fn record(&mut self, kind: Kind, amount: i64, to_call: Option<i64>) -> Parsed<()> {
        let player = &mut self.players[self.cursor];
        player.invested += amount;
        if player.invested >= player.stack {
            return Err("all-in or over-stack action unsupported");
        }
        self.paid[self.cursor] += amount;
        let pot_before = self.frame.pot_end;
        self.frame.pot_end += amount;
        self.frame.actions.push(Action {
            seat: player.seat,
            kind,
            to_call,
            amount,
            pot_before,
            pot_after: self.frame.pot_end,
        });
        Ok(())
    }

    fn refund(&mut self, lines: &mut Lines<'_>) -> Parsed<()> {
        let mut paid = self.paid;
        let winner = paid[self.cursor];
        paid[self.cursor] = 0;
        let excess = winner - paid.into_iter().max().unwrap();
        if excess > 0 {
            let (value, name) = lines
                .next()?
                .strip_prefix("Uncalled bet (")
                .and_then(|s| s.split_once(") returned to "))
                .ok_or("missing uncalled bet return")?;
            if name != self.players[self.cursor].name || cents(value)? != excess {
                return Err("incorrect uncalled bet return");
            }
            self.record(Kind::Return, -excess, None)?;
        }
        Ok(())
    }
}
