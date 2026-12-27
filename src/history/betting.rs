use super::parse::{Lines, Site, cents};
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
                if lines.site == Site::PokerCraft {
                    self.hero = super::pokercraft::deals(lines, round.players)?;
                } else if let Some(deal) = lines.peek().strip_prefix("Dealt to ") {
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
            // An exhausted opponent can only be called or folded to.
            // Later streets still deal the board but have no betting.
            let mut pending = active;
            while pending > 0 && active > 1 {
                let paid = round.paid[round.cursor];
                let remaining = round.remaining();
                let price = (highest - paid).min(remaining);
                let facing_all_in = round.has_all_in();
                if facing_all_in && price == 0 {
                    break;
                }
                let (action, marked) = round.action(lines.next()?)?;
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
                        if highest < min_raise && highest != remaining {
                            return Err("bet below the big blind");
                        }
                        min_raise = highest;
                        pending = active - 1;
                        (Kind::Bet, highest)
                    }
                    Some(("raises", amount)) if highest > 0 && !facing_all_in => {
                        let (by, to) = amount.split_once(" to ").ok_or("expected raise to")?;
                        let (by, to) = (cents(by)?, cents(to)?);
                        if by == 0
                            || highest + by != to
                            || (by < min_raise && to - paid != remaining)
                        {
                            return Err("invalid raise size");
                        }
                        min_raise = by;
                        highest = to;
                        pending = active - 1;
                        (Kind::Raise { to }, to - paid)
                    }
                    _ => return Err("unsupported action or incorrect price"),
                };
                round.record(kind, amount, Some(price), marked)?;
                round.advance();
            }
            let all_in = round.has_all_in();
            if active == 1 || all_in {
                round.refund(lines)?;
            }
            if active > 1 && all_in && !lines.peek().starts_with("*** ") {
                lines.next()?;
                return Err("only a board or showdown may follow a called all-in");
            }
            self.total_pot = frame.pot_end;
            self.streets.push(frame);
            if active == 1 {
                return Ok(());
            }
        }
        let showdown = match lines.site {
            Site::Stars => "*** SHOW DOWN ***",
            Site::PokerCraft => "*** SHOWDOWN ***",
        };
        if lines.next()? != showdown {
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

    fn remaining(&self) -> i64 {
        let player = &self.players[self.cursor];
        player.stack - player.invested
    }

    fn has_all_in(&self) -> bool {
        self.players.iter().any(|p| p.invested == p.stack)
    }

    fn action<'a>(&self, line: &'a str) -> Parsed<(&'a str, bool)> {
        let action = line
            .strip_prefix(&self.players[self.cursor].name)
            .and_then(|s| s.strip_prefix(": "))
            .ok_or("expected action from next seat")?;
        Ok(match action.strip_suffix(" and is all-in") {
            Some(text) => (text, true),
            None => (action, false),
        })
    }

    fn blind(&mut self, line: &str, kind: Kind, amount: i64) -> Parsed<()> {
        let prefix = if matches!(kind, Kind::SmallBlind) {
            "posts small blind "
        } else {
            "posts big blind "
        };
        let (action, marked) = self.action(line)?;
        let amount = amount.min(self.remaining());
        if cents(action.strip_prefix(prefix).ok_or("expected blind")?)? != amount {
            return Err("blind differs from stakes");
        }
        self.record(kind, amount, None, marked)?;
        self.advance();
        Ok(())
    }

    fn record(
        &mut self,
        kind: Kind,
        amount: i64,
        to_call: Option<i64>,
        marked: bool,
    ) -> Parsed<()> {
        let all_in = amount > 0 && amount == self.remaining();
        if amount > self.remaining() {
            return Err("payment exceeds remaining stack");
        }
        if marked && !all_in {
            return Err("all-in marker requires exact stack exhaustion");
        }
        if all_in && self.players.len() != 2 {
            return Err("multiway all-ins and side pots are unsupported");
        }
        let player = &mut self.players[self.cursor];
        player.invested += amount;
        self.paid[self.cursor] += amount;
        let pot_before = self.frame.pot_end;
        self.frame.pot_end += amount;
        self.frame.actions.push(Action {
            seat: player.seat,
            kind,
            all_in,
            to_call,
            amount,
            pot_before,
            pot_after: self.frame.pot_end,
        });
        Ok(())
    }

    fn refund(&mut self, lines: &mut Lines<'_>) -> Parsed<()> {
        // A short call can leave excess with either seat, including a blind.
        let mut paid = self.paid;
        let (seat, &largest) = paid
            .iter()
            .enumerate()
            .max_by_key(|(_, amount)| *amount)
            .unwrap();
        paid[seat] = 0;
        let excess = largest - paid.into_iter().max().unwrap();
        if excess > 0 {
            self.cursor = seat;
            let (value, name) = lines
                .next()?
                .strip_prefix("Uncalled bet (")
                .and_then(|s| s.split_once(") returned to "))
                .ok_or("missing uncalled bet return")?;
            if name != self.players[self.cursor].name || cents(value)? != excess {
                return Err("incorrect uncalled bet return");
            }
            self.record(Kind::Return, -excess, None, false)?;
        }
        Ok(())
    }
}
