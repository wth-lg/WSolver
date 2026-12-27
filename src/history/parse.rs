use super::{Hand, Outcome, Parsed, Player, Record, Showdown, Street};

pub(super) struct Lines<'a> {
    rest: &'a [(usize, &'a str)],
    number: usize,
}

impl<'a> Lines<'a> {
    pub(super) fn peek(&self) -> &'a str {
        self.rest.first().map_or("", |&(_, s)| s)
    }

    pub(super) fn next(&mut self) -> Parsed<&'a str> {
        let &(number, line) = self.rest.split_off_first().ok_or("incomplete hand")?;
        self.number = number;
        Ok(line)
    }

    pub(super) fn expect(&mut self, expected: &'static str) -> Parsed<()> {
        if self.next()? != expected {
            return Err(expected);
        }
        Ok(())
    }
}

pub(super) fn record(block: &[(usize, &str)]) -> Record {
    let line = block.first().map_or(1, |b| b.0);
    let mut lines = Lines {
        rest: block,
        number: line,
    };
    let header = lines
        .peek()
        .strip_prefix("PokerStars Hand #")
        .and_then(|s| s.split_once(": "))
        .filter(|(id, _)| digits(id));
    let result = header
        .ok_or("expected PokerStars Hand #...")
        .and_then(|(_, game)| {
            lines.next()?;
            let mut hand = Hand::start(game, &mut lines)?;
            hand.play(&mut lines)?;
            hand.settle(&mut lines)?;
            Ok(hand)
        });
    Record {
        line,
        id: header.map(|(id, _)| id.to_owned()),
        outcome: match result {
            Ok(hand) => Outcome::Replayed { hand },
            Err(message) => Outcome::Error {
                line_number: lines.number,
                message,
            },
        },
    }
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

// A seat's stack fits u32 cents. Sums across the table fit i64 with room for signed refunds.
pub(super) fn cents(value: &str) -> Parsed<i64> {
    const INVALID: &str = "expected a USD amount with at most two decimal places";
    let value = value.strip_prefix('$').ok_or(INVALID)?;
    let (whole, fraction) = value.split_once('.').unwrap_or((value, "0"));
    if !digits(whole) || !digits(fraction) || fraction.len() > 2 {
        return Err(INVALID);
    }
    let sub =
        fraction.parse::<u32>().map_err(|_| INVALID)? * if fraction.len() == 1 { 10 } else { 1 };
    whole
        .parse::<u32>()
        .ok()
        .and_then(|n| n.checked_mul(100))
        .and_then(|n| n.checked_add(sub))
        .map(i64::from)
        .ok_or("amount too large")
}

fn seat_line(line: &str) -> Parsed<(u8, &str)> {
    let (seat, text) = line
        .strip_prefix("Seat ")
        .and_then(|s| s.split_once(": "))
        .ok_or("expected seat")?;
    Ok((seat.parse().map_err(|_| "invalid seat")?, text))
}

impl Hand {
    fn start(game: &str, lines: &mut Lines<'_>) -> Parsed<Self> {
        let stakes = game
            .strip_prefix("Hold'em No Limit (")
            .and_then(|s| s.split_once(" USD)"))
            .filter(|(_, tail)| tail.is_empty() || tail.starts_with(" - "))
            .and_then(|(s, _)| s.split_once('/'))
            .ok_or("only USD Hold'em No Limit cash hands are supported")?;
        let (small_blind, big_blind) = (cents(stakes.0)?, cents(stakes.1)?);
        if small_blind == 0 || small_blind >= big_blind {
            return Err("invalid stakes");
        }
        let (table, info) = lines
            .next()?
            .strip_prefix("Table '")
            .and_then(|s| s.rsplit_once("' "))
            .ok_or("expected table")?;
        let (capacity, button) = info
            .strip_suffix(" is the button")
            .and_then(|s| s.split_once("-max Seat #"))
            .ok_or("expected button")?;
        let capacity: u8 = capacity.parse().map_err(|_| "invalid table size")?;
        let button = button.parse().map_err(|_| "invalid button")?;
        if !(2..=10).contains(&capacity) || table.is_empty() {
            return Err("unsupported table");
        }
        let mut players: Vec<Player> = Vec::new();
        while lines.peek().starts_with("Seat ") {
            let (seat, text) = seat_line(lines.next()?)?;
            let (name, stack) = text
                .strip_suffix(" in chips)")
                .and_then(|s| s.rsplit_once(" ("))
                .ok_or("invalid seat or unsupported player status")?;
            if !(1..=capacity).contains(&seat)
                || name.is_empty()
                || name.contains(": ")
                || players.iter().any(|p| p.name == name || p.seat == seat)
            {
                return Err("invalid or duplicate player");
            }
            let stack = cents(stack)?;
            if stack == 0 {
                return Err("empty stack");
            }
            players.push(Player {
                seat,
                name: name.to_owned(),
                stack,
                cards: None,
                folded_on: None,
                mucked: false,
                invested: 0,
                collected: 0,
            });
        }
        if players.len() < 2 {
            return Err("missing seats");
        }
        players.sort_by_key(|p| p.seat);
        Ok(Self {
            table: table.to_owned(),
            button,
            currency: "USD",
            small_blind,
            big_blind,
            players,
            hero: None,
            streets: Vec::new(),
            showdown: Showdown::None,
            total_pot: 0,
            rake: 0,
            hero_net: None,
        })
    }

    pub(super) fn deal(&self, line: &str, street: Street, board: &mut Vec<String>) -> Parsed<()> {
        let bad = "incorrect board or street";
        let cards = line.strip_suffix(']').ok_or(bad)?;
        if street == Street::Flop {
            board.extend(
                cards
                    .strip_prefix("*** FLOP *** [")
                    .ok_or(bad)?
                    .split_whitespace()
                    .map(str::to_owned),
            );
            if board.len() != 3 {
                return Err(bad);
            }
        } else {
            let prefix = if street == Street::Turn {
                "*** TURN *** ["
            } else {
                "*** RIVER *** ["
            };
            let (previous, card) = cards
                .strip_prefix(prefix)
                .and_then(|s| s.split_once("] ["))
                .ok_or(bad)?;
            if previous != board.join(" ") {
                return Err(bad);
            }
            board.push(card.to_owned());
        }
        Ok(())
    }

    fn settle(&mut self, lines: &mut Lines<'_>) -> Parsed<()> {
        let showdown = self
            .players
            .iter()
            .filter(|p| p.folded_on.is_none())
            .count()
            > 1;
        let mut collected = 0;
        loop {
            let line = lines.next()?;
            if line == "*** SUMMARY ***" {
                break;
            }
            if let Some((name, value)) = line
                .strip_suffix(" from pot")
                .and_then(|s| s.rsplit_once(" collected "))
            {
                let player = self.live(name)?;
                let amount = cents(value)?;
                if amount == 0 || player.collected != 0 || player.mucked {
                    return Err("invalid collection");
                }
                player.collected = amount;
                collected += amount;
            } else {
                let (name, desc) = line.split_once(": ").ok_or("unsupported settlement line")?;
                let player = self.live(name)?;
                match desc {
                    "doesn't show hand" if !showdown => (),
                    "mucks hand" if showdown && player.collected == 0 => player.mucked = true,
                    _ => {
                        let (cards, label) = desc
                            .strip_prefix("shows [")
                            .and_then(|s| s.split_once(']'))
                            .ok_or("unsupported showdown line")?;
                        if player.mucked
                            || !(label.is_empty()
                                || (label.starts_with(" (") && label.ends_with(')')))
                        {
                            return Err("invalid show");
                        }
                        player.reveal(cards)?;
                    }
                }
            }
        }
        let (pot, rake) = lines
            .next()?
            .strip_prefix("Total pot ")
            .and_then(|s| s.split_once(" | Rake "))
            .ok_or("expected total pot and rake")?;
        self.rake = cents(rake)?;
        if cents(pot)? != self.total_pot
            || collected == 0
            || collected + self.rake != self.total_pot
        {
            return Err("actions, total pot, collections and rake do not balance");
        }
        let board = &self.streets.last().unwrap().board;
        if lines.peek().starts_with("Board ")
            && (board.is_empty() || lines.next()? != format!("Board [{}]", board.join(" ")))
        {
            return Err("summary board differs from play");
        }
        let mut seen = [false; 11];
        while !lines.rest.is_empty() {
            let (seat, text) = seat_line(lines.next()?)?;
            let player = self
                .players
                .iter_mut()
                .find(|p| p.seat == seat)
                .ok_or("unknown summary seat")?;
            if seen[seat as usize] {
                return Err("duplicate summary seat");
            }
            seen[seat as usize] = true;
            player.summary(text)?;
        }
        let mut known = Vec::new();
        for card in board
            .iter()
            .chain(self.players.iter().flat_map(|p| p.cards.iter().flatten()))
        {
            if !matches!(
                card.as_bytes(),
                [
                    b'2'..=b'9' | b'T' | b'J' | b'Q' | b'K' | b'A',
                    b'c' | b'd' | b'h' | b's'
                ]
            ) || known.contains(&card)
            {
                return Err("invalid or duplicate card");
            }
            known.push(card);
        }
        if showdown {
            self.showdown = if self
                .players
                .iter()
                .any(|p| p.folded_on.is_none() && (p.cards.is_none() || p.mucked))
            {
                Showdown::Incomplete
            } else {
                Showdown::AllShown
            };
        }
        self.hero_net = self
            .players
            .iter()
            .find(|p| Some(p.seat) == self.hero)
            .map(|p| p.collected - p.invested);
        Ok(())
    }

    fn live(&mut self, name: &str) -> Parsed<&mut Player> {
        self.players
            .iter_mut()
            .find(|p| p.name == name && p.folded_on.is_none())
            .ok_or("unknown or folded player")
    }
}

impl Player {
    pub(super) fn reveal(&mut self, cards: &str) -> Parsed<()> {
        let (first, second) = cards.split_once(' ').ok_or("expected two hole cards")?;
        if let Some([a, b]) = &self.cards {
            if !(a == first && b == second || a == second && b == first) {
                return Err("conflicting hole cards");
            }
        } else {
            self.cards = Some([first.to_owned(), second.to_owned()]);
        }
        Ok(())
    }

    fn summary(&mut self, text: &str) -> Parsed<()> {
        let bad = "summary seat differs from play";
        let mut desc = text
            .strip_prefix(&self.name)
            .and_then(|s| s.strip_prefix(' '))
            .ok_or(bad)?;
        for tag in ["(button) ", "(small blind) ", "(big blind) "] {
            desc = desc.strip_prefix(tag).unwrap_or(desc);
        }
        if let Some(street) = self.folded_on {
            let expected = match street {
                Street::Preflop => "folded before Flop",
                Street::Flop => "folded on the Flop",
                Street::Turn => "folded on the Turn",
                Street::River => "folded on the River",
            };
            return if desc.strip_suffix(" (didn't bet)").unwrap_or(desc) == expected {
                Ok(())
            } else {
                Err(bad)
            };
        }
        if let Some(rest) = desc.strip_prefix("mucked [") {
            if self.collected != 0 {
                return Err(bad);
            }
            self.mucked = true;
            return self.reveal(rest.strip_suffix(']').ok_or(bad)?);
        }
        if let Some(rest) = desc.strip_prefix("showed [") {
            let (cards, outcome) = rest.split_once("] and ").ok_or(bad)?;
            self.reveal(cards)?;
            if self.collected == 0 && (outcome == "lost" || outcome.starts_with("lost with ")) {
                return Ok(());
            }
            desc = outcome;
        }
        let (amount, label) = desc
            .strip_prefix("collected (")
            .or_else(|| desc.strip_prefix("won ("))
            .and_then(|s| s.split_once(')'))
            .ok_or(bad)?;
        if self.collected == 0
            || cents(amount)? != self.collected
            || !(label.is_empty() || label.starts_with(" with "))
        {
            return Err(bad);
        }
        Ok(())
    }
}
