use super::{
    Awards, Disclosure, Hand, Outcome, Parsed, Player, Record, Showdown, Street, acr, pokercraft,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Site {
    Stars,
    PokerCraft,
    Acr,
}

pub(super) struct Lines<'a> {
    pub(super) site: Site,
    pub(super) running_fees: i64,
    // Validated ACR seat notices can appear between the two blind posts.
    notices: Vec<usize>,
    rest: &'a [(usize, &'a str)],
    number: usize,
    known: Vec<[u8; 2]>,
}

impl<'a> Lines<'a> {
    pub(super) fn peek(&self) -> &'a str {
        self.rest.first().map_or("", |&(_, s)| s)
    }

    pub(super) fn next(&mut self) -> Parsed<&'a str> {
        let &(number, line) = self.rest.split_off_first().ok_or("incomplete hand")?;
        self.number = number;
        self.skip_notices();
        Ok(line)
    }

    fn skip_notices(&mut self) {
        while let Some(&notice) = self.notices.last()
            && self.rest.first().is_some_and(|&(n, _)| n == notice)
        {
            self.rest = &self.rest[1..];
            self.notices.pop();
        }
    }

    fn keep_dealt(&mut self, players: &mut Vec<Player>, mut inactive: [bool; 11]) -> Parsed<()> {
        // Only look as far as two blinds plus at most one notice per seat.
        // Leave every unrecognized line for the strict action parser.
        for &(n, row) in self.rest.iter().take(2 + players.len()) {
            if row == "*** HOLE CARDS ***" {
                break;
            }
            if let Some(name) = acr::inactive(row) {
                let Some(p) = players.iter().find(|p| p.name == name) else {
                    self.number = n;
                    return Err("unknown ACR seat waiting for a hand");
                };
                if std::mem::replace(&mut inactive[p.seat as usize], true) {
                    self.number = n;
                    return Err("repeated ACR inactive player");
                }
                self.notices.push(n);
            }
        }
        self.notices.reverse();
        players.retain(|p| !inactive[p.seat as usize]);
        self.skip_notices();
        Ok(())
    }
}

pub(super) fn record(block: &[(usize, &str)], awards: Awards) -> Record {
    let (line, first) = block.first().copied().unwrap_or((1, ""));
    let (site, text, separator) = if let Some(s) = first.strip_prefix("Hand #") {
        (Site::Acr, Some(s), " - ")
    } else if let Some(s) = first.strip_prefix("Poker Hand #") {
        (Site::PokerCraft, Some(s), ": ")
    } else {
        (Site::Stars, first.strip_prefix("PokerStars Hand #"), ": ")
    };
    let mut lines = Lines {
        site,
        running_fees: 0,
        notices: Vec::new(),
        rest: block,
        number: line,
        known: Vec::new(),
    };
    let header = text
        .and_then(|s| s.split_once(separator))
        .filter(|(id, _)| match site {
            Site::Acr => id.len() <= 20 && digits(id) && !id.trim_start_matches('0').is_empty(),
            Site::Stars => digits(id),
            Site::PokerCraft => id
                .strip_prefix("HD")
                .or_else(|| id.strip_prefix("RC"))
                .is_some_and(digits),
        });
    let result = header
        .ok_or(match site {
            Site::Acr => "expected an ACR cash hand number and game",
            _ if first.starts_with("Game Hand #") => "ACR tournament hands are unsupported",
            Site::Stars => "expected PokerStars Hand #...",
            Site::PokerCraft => "expected a PokerCraft HD or RC cash hand number",
        })
        .and_then(|(_, game)| {
            lines.next()?;
            let mut hand = Hand::start(game.trim_start(), &mut lines)?;
            if site == Site::Acr {
                hand.play_with(&mut lines, super::betting::AllIns::HeadsUpStreet)?;
            } else {
                hand.play(&mut lines)?;
            }
            hand.settle(&mut lines, awards)?;
            Ok(hand)
        });
    Record {
        line,
        id: header.map(|(id, _)| {
            if site == Site::Acr {
                format!("ACR{id}")
            } else {
                id.to_owned()
            }
        }),
        ohh: None,
        played: header.and_then(|(_, game)| {
            if site == Site::Acr {
                acr::timestamp(game)
            } else {
                super::Played::header(game)
            }
        }),
        review: result.as_ref().ok().map(super::review::Review::from_hand),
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

pub(super) fn seat_line(line: &str) -> Parsed<(u8, &str)> {
    let (seat, text) = line
        .strip_prefix("Seat ")
        .and_then(|s| s.split_once(": "))
        .ok_or("expected seat")?;
    Ok((seat.parse().map_err(|_| "invalid seat")?, text))
}

impl Hand {
    fn start(game: &str, lines: &mut Lines<'_>) -> Parsed<Self> {
        let stakes = match lines.site {
            Site::Acr => acr::stakes(game)?,
            Site::PokerCraft => pokercraft::stakes(game)?,
            Site::Stars => game
                .strip_prefix("Hold'em No Limit (")
                .and_then(|s| s.split_once(" USD)"))
                .filter(|(_, tail)| tail.is_empty() || tail.starts_with(" - "))
                .and_then(|(s, _)| s.split_once('/'))
                .ok_or("only USD Hold'em No Limit cash hands are supported")?,
        };
        let (small_blind, big_blind) = (cents(stakes.0)?, cents(stakes.1)?);
        if small_blind == 0 || small_blind >= big_blind {
            return Err("invalid stakes");
        }
        let line = lines.next()?;
        let (table, info) = if lines.site == Site::Acr {
            acr::table(line)?
        } else {
            line.strip_prefix("Table '")
                .and_then(|s| s.rsplit_once("' "))
                .ok_or("expected table")?
        };
        let (capacity, button) = info
            .strip_suffix(" is the button")
            .and_then(|s| s.split_once("-max Seat #"))
            .ok_or("expected button")?;
        let capacity: u8 = capacity.parse().map_err(|_| "invalid table size")?;
        if lines.site == Site::Acr && capacity > 9 {
            return Err("expected an ACR cash table of up to nine seats");
        }
        let button = button.parse().map_err(|_| "invalid button")?;
        if !(2..=10).contains(&capacity) || table.is_empty() {
            return Err("unsupported table");
        }
        let mut players: Vec<Player> = Vec::new();
        let mut inactive = [false; 11];
        while lines.peek().starts_with("Seat ") {
            let (seat, text) = seat_line(lines.next()?)?;
            let (text, absent) = if lines.site == Site::Acr
                && let Some(text) = text.strip_suffix(" is sitting out")
            {
                (text, true)
            } else {
                (text, false)
            };
            let (name, stack) = text
                .strip_suffix(if lines.site == Site::Acr {
                    ")"
                } else {
                    " in chips)"
                })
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
            inactive[seat as usize] = absent;
            if stack == 0 && !absent {
                return Err("empty stack");
            }
            players.push(Player {
                seat,
                name: name.to_owned(),
                stack,
                cards: None,
                folded_on: None,
                disclosure: Disclosure::Unreported,
                invested: 0,
                collected: 0,
            });
        }
        if lines.site == Site::Acr {
            lines.keep_dealt(&mut players, inactive)?;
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
            jackpot_fee: 0,
            hero_net: None,
        })
    }
}

impl Lines<'_> {
    fn card(&mut self, text: &str) -> Parsed<String> {
        let card: [u8; 2] = text.as_bytes().try_into().map_err(|_| "invalid card")?;
        if !b"23456789TJQKA".contains(&card[0]) || !b"cdhs".contains(&card[1]) {
            return Err("invalid card");
        }
        if self.known.contains(&card) {
            return Err("duplicate card");
        }
        self.known.push(card);
        Ok(text.to_owned())
    }

    pub(super) fn deal(&mut self, street: Street, board: &mut Vec<String>) -> Parsed<()> {
        let bad = "incorrect board or street";
        let line = self.next()?;
        if line.starts_with("*** FIRST ") || line.starts_with("*** SECOND ") {
            return Err("multiple board runouts are unsupported");
        }
        let cards = line.strip_suffix(']').ok_or(bad)?;
        if street == Street::Flop {
            for card in cards
                .strip_prefix("*** FLOP *** [")
                .ok_or(bad)?
                .split_whitespace()
            {
                board.push(self.card(card)?);
            }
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
            board.push(self.card(card)?);
        }
        Ok(())
    }
}

impl Hand {
    fn settle(&mut self, lines: &mut Lines<'_>, awards: Awards) -> Parsed<()> {
        let showdown = self
            .players
            .iter()
            .filter(|p| p.folded_on.is_none())
            .count()
            > 1;
        if lines.site == Site::Acr {
            acr::settle(self, lines, showdown)?;
        } else {
            let collected = self.awards(lines, showdown)?;
            self.summary(lines, collected)?;
        }
        if showdown {
            // ACR has no historical reader that predates winner validation.
            self.showdown = super::settlement::showdown(
                self,
                if lines.site == Site::Acr {
                    Awards::Current
                } else {
                    awards
                },
            )?;
        }
        self.hero_net = self
            .players
            .iter()
            .find(|p| Some(p.seat) == self.hero)
            .map(|p| p.collected - p.invested);
        Ok(())
    }

    fn awards(&mut self, lines: &mut Lines<'_>, showdown: bool) -> Parsed<i64> {
        let mut collected = 0;
        loop {
            let line = lines.next()?;
            if line == "*** SUMMARY ***" {
                break;
            }
            if line.contains(" from side pot") || line.ends_with(" from main pot") {
                return Err("side pots are unsupported");
            }
            if let Some((name, value)) = line
                .strip_suffix(" from pot")
                .and_then(|s| s.rsplit_once(" collected "))
            {
                let player = self.live(name)?;
                let amount = cents(value)?;
                if amount == 0 || player.collected != 0 || player.disclosure == Disclosure::Mucked {
                    return Err("invalid collection");
                }
                player.collected = amount;
                collected += amount;
            } else {
                let (name, desc) = line.split_once(": ").ok_or("unsupported settlement line")?;
                let player = self.live(name)?;
                if player.disclosure != Disclosure::Unreported {
                    return Err("duplicate showdown action");
                }
                player.disclosure = match desc {
                    "doesn't show hand" if !showdown => Disclosure::NotShown,
                    "mucks hand" if showdown && player.collected == 0 => Disclosure::Mucked,
                    _ => {
                        let (cards, label) = desc
                            .strip_prefix("shows [")
                            .and_then(|s| s.split_once(']'))
                            .ok_or("unsupported showdown line")?;
                        if !(label.is_empty() || (label.starts_with(" (") && label.ends_with(')')))
                        {
                            return Err("invalid show");
                        }
                        if lines.site == Site::PokerCraft {
                            pokercraft::check_description(label)?;
                        }
                        player.reveal(cards, lines)?;
                        Disclosure::Shown
                    }
                };
            }
        }
        Ok(collected)
    }

    fn summary(&mut self, lines: &mut Lines<'_>, collected: i64) -> Parsed<()> {
        let (pot, rake) = lines
            .next()?
            .strip_prefix("Total pot ")
            .and_then(|s| s.split_once(" | Rake "))
            .ok_or("expected total pot and rake")?;
        self.rake = match lines.site {
            Site::Acr => return Err("expected an ACR summary"),
            Site::Stars => cents(rake)?,
            Site::PokerCraft => pokercraft::rake(rake)?,
        };
        if cents(pot)? != self.total_pot || collected == 0 || collected != self.net_pot() {
            return Err("actions, total pot, collections and rake do not balance");
        }
        let board = &self.streets.last().unwrap().board;
        if lines.peek().starts_with("Board ")
            || (lines.site == Site::PokerCraft && !board.is_empty())
        {
            let summary = lines.next()?;
            if board.is_empty() || summary != format!("Board [{}]", board.join(" ")) {
                return Err("summary board differs from play");
            }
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
            let blinds = &self.streets[0].actions;
            let mut desc = text
                .strip_prefix(&player.name)
                .and_then(|s| s.strip_prefix(' '))
                .ok_or("wrong player in summary")?;
            for (tag, expected) in [
                ("(button) ", self.button),
                ("(small blind) ", blinds[0].seat),
                ("(big blind) ", blinds[1].seat),
            ] {
                if let Some(rest) = desc.strip_prefix(tag) {
                    if seat != expected {
                        return Err("wrong position in summary");
                    }
                    desc = rest;
                }
            }
            player.summary(desc, lines)?;
        }
        if lines.site == Site::PokerCraft && self.players.iter().any(|p| !seen[p.seat as usize]) {
            return Err("incomplete PokerCraft seat summary");
        }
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
    pub(super) fn reveal(&mut self, cards: &str, lines: &mut Lines<'_>) -> Parsed<()> {
        let (first, second) = cards.split_once(' ').ok_or("expected two hole cards")?;
        if let Some([a, b]) = &self.cards {
            if !(a == first && b == second || a == second && b == first) {
                return Err("conflicting hole cards");
            }
        } else {
            self.cards = Some([lines.card(first)?, lines.card(second)?]);
        }
        Ok(())
    }

    fn summary(&mut self, mut desc: &str, lines: &mut Lines<'_>) -> Parsed<()> {
        let bad = "summary seat differs from play";
        if lines.site == Site::PokerCraft
            && let Some((_, label)) = desc.split_once(" with ")
        {
            pokercraft::check_description(label)?;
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
            if self.collected != 0 || self.disclosure == Disclosure::Shown {
                return Err(bad);
            }
            self.disclosure = Disclosure::Mucked;
            return self.reveal(rest.strip_suffix(']').ok_or(bad)?, lines);
        }
        if let Some(rest) = desc.strip_prefix("showed [") {
            if matches!(self.disclosure, Disclosure::Mucked | Disclosure::NotShown) {
                return Err(bad);
            }
            self.disclosure = Disclosure::Shown;
            let (cards, outcome) = rest.split_once("] and ").ok_or(bad)?;
            self.reveal(cards, lines)?;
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
