use super::{Action, Frame, Hand, Kind, Parsed, Player, Street};

mod text;

/// Consume events in order, validating the deal and street markers at the source.
/// Only the ledger advances seats and moves chips. `paid` is this actor’s street total.
pub(super) trait Source {
    fn wager(&mut self, actor: &Player, paid: i64) -> Parsed<Play>;
    fn hole_cards(&mut self, players: &mut [Player]) -> Parsed<Option<u8>>;
    fn board(&mut self, street: Street, board: &mut Vec<String>, pot: i64) -> Parsed<()>;
    fn refund(&mut self, player: &Player, amount: i64) -> Parsed<()>;
    fn called_all_in(&mut self) -> Parsed<()>;
    fn showdown(&mut self) -> Parsed<()>;
}

pub(super) struct Play {
    pub seat: u8,
    pub wager: Wager,
    /// Omission makes no assertion. An explicit flag must agree with the debit.
    pub all_in: Option<bool>,
}

// Surface a malformed amount only after the action is legal in this position.
pub(super) enum Wager {
    SmallBlind(Parsed<u32>),
    BigBlind(Parsed<u32>),
    Fold,
    Check,
    Call(Parsed<u32>),
    Bet(Parsed<u32>),
    Raise(Parsed<Raise>),
    Unsupported,
}

pub(super) struct Raise {
    /// New chips paid now, including the call.
    pub debit: u32,
    /// Extra amount over the table high, if stated separately.
    pub by: Option<u32>,
}

#[derive(Clone, Copy)]
pub(super) enum AllIns {
    TwoDealt,
    HeadsUpStreet,
}

impl AllIns {
    // Decide once, before any folds on this street. A called all-in on an
    // earlier street leaves only a runout, even if two seats are still live.
    fn allowed(self, players: &[Player]) -> bool {
        if players.len() == 2 {
            return true;
        }
        if matches!(self, Self::TwoDealt) {
            return false;
        }
        let mut live = players.iter().filter(|p| p.folded_on.is_none());
        matches!((live.next(), live.next(), live.next()), (Some(a), Some(b), None)
            if a.invested == b.invested && a.invested < a.stack && b.invested < b.stack)
    }
}

impl Hand {
    /// Start with the validated stakes and fresh, seat-sorted players from the reader.
    pub(super) fn play(&mut self, source: &mut impl Source) -> Parsed<()> {
        self.play_with(source, AllIns::TwoDealt)
    }

    pub(super) fn play_with(&mut self, source: &mut impl Source, all_ins: AllIns) -> Parsed<()> {
        let mut board = Vec::new();
        let button = self
            .players
            .iter()
            .position(|p| p.seat == self.button)
            .ok_or("button seat is empty")?;
        let mut active = self.players.len();
        for street in [Street::Preflop, Street::Flop, Street::Turn, Street::River] {
            if street != Street::Preflop {
                source.board(street, &mut board, self.total_pot)?;
            }
            let mut frame = Frame {
                street,
                board: board.clone(),
                pot_start: self.total_pot,
                actions: Vec::new(),
                pot_end: self.total_pot,
            };
            let mut round = Round {
                allow_all_in: all_ins.allowed(&self.players),
                players: &mut self.players,
                paid: [0; 10],
                cursor: button,
                frame: &mut frame,
            };
            if street == Street::Preflop {
                if active > 2 {
                    round.advance();
                }
                round.blind(source, Kind::SmallBlind, self.small_blind)?;
                round.blind(source, Kind::BigBlind, self.big_blind)?;
                self.hero = source.hole_cards(round.players)?;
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
                let play = round.next(source)?;
                pending -= 1;
                let (kind, amount) = match play.wager {
                    Wager::Fold => {
                        round.players[round.cursor].folded_on = Some(street);
                        active -= 1;
                        (Kind::Fold, 0)
                    }
                    Wager::Check if price == 0 => (Kind::Check, 0),
                    Wager::Call(amount) if price > 0 && i64::from(amount?) == price => {
                        (Kind::Call, price)
                    }
                    Wager::Bet(amount) if highest == 0 => {
                        highest = i64::from(amount?);
                        if highest < min_raise && highest != remaining {
                            return Err("bet below the big blind");
                        }
                        min_raise = highest;
                        pending = active - 1;
                        (Kind::Bet, highest)
                    }
                    Wager::Raise(raise) if highest > 0 && !facing_all_in => {
                        let raise = raise?;
                        let debit = i64::from(raise.debit);
                        let to = paid + debit;
                        let by = to - highest;
                        if by <= 0
                            || raise.by.is_some_and(|n| i64::from(n) != by)
                            || (by < min_raise && debit != remaining)
                        {
                            return Err("invalid raise size");
                        }
                        min_raise = by;
                        highest = to;
                        pending = active - 1;
                        (Kind::Raise { to }, debit)
                    }
                    _ => return Err("unsupported action or incorrect price"),
                };
                round.record(kind, amount, Some(price), play.all_in)?;
                round.advance();
            }
            let all_in = round.has_all_in();
            if active == 1 || all_in {
                round.refund(source)?;
            }
            if active > 1 && all_in {
                source.called_all_in()?;
            }
            self.total_pot = frame.pot_end;
            self.streets.push(frame);
            if active == 1 {
                return Ok(());
            }
        }
        source.showdown()
    }
}

struct Round<'a> {
    allow_all_in: bool,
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

    fn next(&self, source: &mut impl Source) -> Parsed<Play> {
        let actor = &self.players[self.cursor];
        let play = source.wager(actor, self.paid[self.cursor])?;
        if play.seat != actor.seat {
            return Err("expected action from next seat");
        }
        Ok(play)
    }

    fn blind(&mut self, source: &mut impl Source, kind: Kind, amount: i64) -> Parsed<()> {
        let play = self.next(source)?;
        let posted = match (&kind, play.wager) {
            (Kind::SmallBlind, Wager::SmallBlind(n)) | (Kind::BigBlind, Wager::BigBlind(n)) => n?,
            _ => return Err("expected blind"),
        };
        let amount = amount.min(self.remaining());
        if i64::from(posted) != amount {
            return Err("blind differs from stakes");
        }
        self.record(kind, amount, None, play.all_in)?;
        self.advance();
        Ok(())
    }

    fn record(
        &mut self,
        kind: Kind,
        amount: i64,
        to_call: Option<i64>,
        marked: Option<bool>,
    ) -> Parsed<()> {
        let all_in = amount > 0 && amount == self.remaining();
        if amount > self.remaining() {
            return Err("payment exceeds remaining stack");
        }
        if marked == Some(false) && all_in {
            return Err("payment exhausts the stack despite a false all-in flag");
        }
        if marked == Some(true) && !all_in {
            return Err("all-in marker requires exact stack exhaustion");
        }
        if all_in && !self.allow_all_in {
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

    fn refund(&mut self, source: &mut impl Source) -> Parsed<()> {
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
            source.refund(&self.players[seat], excess)?;
            self.record(Kind::Return, -excess, None, None)?;
        }
        Ok(())
    }
}
