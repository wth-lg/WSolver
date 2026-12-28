//! Heads-up cash preflop with two full live blinds, no ante or rake.
//! [Ledger] uses the caller's seat order. [Ledger::flop] switches to
//! postflop order, big blind first (OOP), then button (IP).

use super::Action;

#[derive(Clone, Copy, Debug)]
pub struct Game {
    pub button: usize,
    /// Whole ticks before posting.
    pub stacks: [u32; 2],
    pub small_blind: u32,
    pub big_blind: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Decision(Decision),
    Flop { first: usize },
    Showdown,
    Fold { folder: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub actor: usize,
    /// Additional debit, capped at chips behind. Zero permits only a check or raise.
    pub call: u32,
    /// Minimum full raise total before stack constraints.
    pub min_full_to: u64,
    /// Raw pot-sized raise total assuming a full call and unlimited stacks.
    pub pot_to: u64,
    /// Highest legal total, or None if raising is closed. Below the full
    /// floor this is the only legal raise, a short all-in.
    pub max_to: Option<u32>,
}

impl Decision {
    /// When a full raise cannot fit, only the exact remaining stack can raise.
    pub fn short_all_in_to(self) -> Option<u32> {
        self.max_to.filter(|&to| u64::from(to) < self.min_full_to)
    }
}

/// Before awarding the pot, after returning unmatched chips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settlement {
    pub uncalled: [u32; 2],
    pub contested: u32,
    pub behind: [u32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Ledger {
    game: Game,
    paid: [u32; 2],
    status: Status,
}

/// Start of postflop betting. All pairs here are in OOP, IP order.
#[derive(Clone, Debug)]
pub struct Flop {
    /// Original seat indices, also used to reorder private ranges.
    pub seats: [usize; 2],
    /// Preflop contributions already included in the pot.
    pub paid: [u32; 2],
    pub game: super::Game,
}

impl Game {
    /// Post, then validate every (seat, action) in order. An empty line
    /// quotes the first decision. The combined stacks must fit u32 ticks.
    pub fn replay(self, line: &[(usize, Action)]) -> Result<Ledger, &'static str> {
        if self.button > 1 {
            return Err("button must be seat 0 or 1");
        }
        if self.small_blind == 0 || self.small_blind > self.big_blind {
            return Err("expected positive blinds with small blind at most big blind");
        }
        self.stacks[0]
            .checked_add(self.stacks[1])
            .ok_or("combined stacks exceed u32 ticks")?;
        let mut paid = [self.big_blind; 2];
        paid[self.button] = self.small_blind;
        if (0..2).any(|i| paid[i] > self.stacks[i]) {
            return Err("each stack must cover its full blind");
        }
        let root = Ledger {
            game: self,
            paid,
            status: self.next(paid, self.button, u64::from(self.big_blind)),
        };
        line.iter()
            .try_fold(root, |ledger, &(seat, action)| ledger.play(seat, action))
    }

    fn next(self, paid: [u32; 2], actor: usize, minimum: u64) -> Status {
        let other = 1 - actor;
        let high = paid[other];
        let owed = high - paid[actor];
        let behind = self.stacks[actor] - paid[actor];
        let opponent_all_in = high == self.stacks[other];
        if behind == 0 || (opponent_all_in && owed == 0) {
            return Status::Showdown;
        }
        // Matching the price would put exactly two live contributions of
        // 'high' in the pot. The raw total can exceed u32 even on a valid deal.
        let pot_to = 3 * u64::from(high);
        let max_to = (!opponent_all_in && behind > owed)
            .then(|| pot_to.min(u64::from(self.stacks[actor])) as u32);
        Status::Decision(Decision {
            actor,
            call: owed.min(behind),
            min_full_to: u64::from(high) + minimum,
            pot_to,
            max_to,
        })
    }
}

impl Ledger {
    pub fn status(self) -> Status {
        self.status
    }

    /// Gross payments, including blinds and chips that may be returned.
    pub fn committed(self) -> [u32; 2] {
        self.paid
    }

    /// Chips behind before refunds. See [Self::settlement] for final stacks.
    pub fn behind(self) -> [u32; 2] {
        std::array::from_fn(|i| self.game.stacks[i] - self.paid[i])
    }

    /// Pot before refunds. The checked combined stacks bound every pot.
    pub fn pot(self) -> u32 {
        self.paid[0] + self.paid[1]
    }

    /// Quote the extra ticks paid now. Calls name this cost, raises name
    /// the new total. The blinds are live, so Bet is never legal.
    pub fn debit(self, seat: usize, action: Action) -> Result<u32, &'static str> {
        let next = self.play(seat, action)?;
        Ok(next.paid[seat] - self.paid[seat])
    }

    pub fn play(mut self, seat: usize, action: Action) -> Result<Self, &'static str> {
        let Status::Decision(d) = self.status else {
            return Err("preflop betting is closed");
        };
        if seat != d.actor {
            return Err("seat is not next to act");
        }
        let other = 1 - seat;
        let high = self.paid[other];
        let passive = if d.call == 0 {
            Action::Check
        } else {
            Action::Call(d.call)
        };
        self.status = match action {
            Action::Fold if d.call > 0 => Status::Fold { folder: seat },
            Action::RaiseTo(to) => {
                if !d.max_to.is_some_and(|max| to <= max && to > high) {
                    return Err("raise unavailable or outside the pot or stack limit");
                }
                if u64::from(to) < d.min_full_to && to != self.game.stacks[seat] {
                    return Err("only an all-in may raise below the minimum");
                }
                self.paid[seat] = to;
                let previous = d.min_full_to - u64::from(high);
                self.game
                    .next(self.paid, other, previous.max(u64::from(to - high)))
            }
            _ if action == passive => {
                self.paid[seat] += d.call;
                if (0..2).any(|i| self.paid[i] == self.game.stacks[i]) {
                    Status::Showdown
                } else if seat == self.game.button && high == self.game.big_blind {
                    // A complete (or check with equal blinds) leaves BB its option.
                    self.game.next(self.paid, other, u64::from(high))
                } else {
                    Status::Flop {
                        first: 1 - self.game.button,
                    }
                }
            }
            _ => return Err("action or call amount unavailable at this decision"),
        };
        Ok(self)
    }

    /// Carry a matched, live pot into the supplied flop, turn and river
    /// menus (each in OOP, IP order). [super::Tree::new] validates the menus.
    pub fn flop(self, [flop, turn, river]: [super::Round; 3]) -> Result<Flop, &'static str> {
        let Status::Flop { first } = self.status else {
            return Err("finish preflop betting with both players still in and chips behind");
        };
        let seats = [first, self.game.button];
        let behind = self.behind();
        Ok(Flop {
            seats,
            paid: seats.map(|i| self.paid[i]),
            game: super::Game {
                start: super::Street::Flop,
                pot: self.pot(),
                stacks: seats.map(|i| behind[i]),
                min_bet: self.game.big_blind,
                flop,
                turn,
                river,
            },
        })
    }

    /// Available on a fold, called all-in or handoff to a played flop.
    pub fn settlement(self) -> Option<Settlement> {
        if matches!(self.status, Status::Decision(_)) {
            return None;
        }
        let matched = self.paid[0].min(self.paid[1]);
        Some(Settlement {
            uncalled: self.paid.map(|x| x - matched),
            contested: 2 * matched,
            behind: self.game.stacks.map(|x| x - matched),
        })
    }
}

#[test]
fn facing_a_pot_raise_and_shove() -> Result<(), &'static str> {
    use Action::*;
    let game = Game {
        button: 1,
        stacks: [16, 16],
        small_blind: 1,
        big_blind: 2,
    };
    let bb = game.replay(&[(1, RaiseTo(6))])?;
    assert_eq!(
        bb.status(),
        Status::Decision(Decision {
            actor: 0,
            call: 4,
            min_full_to: 10,
            pot_to: 18,
            max_to: Some(16),
        })
    );
    assert_eq!(bb.debit(0, RaiseTo(16))?, 14);
    let facing = bb.play(0, RaiseTo(16))?;
    assert_eq!(facing.pot(), 22);
    assert_eq!(
        facing.play(1, Call(10))?.settlement().unwrap().contested,
        32
    );
    assert_eq!(
        facing.play(1, Fold)?.settlement().unwrap().uncalled,
        [10, 0]
    );
    Ok(())
}
