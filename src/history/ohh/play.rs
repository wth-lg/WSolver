use super::{
    Location, label,
    wire::{Event, Header, Limit, Pot, Raw, Round, Seat, Win},
};
use crate::history::{
    Awards, Disclosure, Hand, Parsed, Player, Showdown, Street,
    betting::{AllIns, Play, Raise, Source, Wager},
    settlement,
};

pub(super) fn hand<'a, const MAX: usize>(
    h: &Header<'a, MAX>,
    at: &mut Location<'a>,
    all_ins: AllIns,
) -> Parsed<Hand> {
    if h.spec_version != "1.4.9" {
        return Err("expected OHH spec_version 1.4.9");
    }
    if h.game_type != "Holdem" || h.currency != "USD" || h.tournament == Some(true) {
        return Err("only USD Holdem cash hands are supported");
    }
    if h.flags
        .as_deref()
        .unwrap_or_default()
        .iter()
        .any(|flag| flag != "Observed" || h.hero_player_id.is_some())
        || h.ante_amount.unwrap_or_default().0 != 0
    {
        return Err("unsupported hand flags or ante");
    }
    let sb = i64::from(h.small_blind_amount.0);
    let bb = i64::from(h.big_blind_amount.0);
    if sb == 0 || sb >= bb || !(2..=10).contains(&h.table_size) {
        return Err("invalid blinds or table size");
    }
    if !(1..=5).contains(&h.rounds.len()) {
        return Err("expected Preflop through at most one Showdown");
    }
    let limit: Limit = at.decode(h.bet_limit.get())?;
    if limit.bet_type != "NL" || limit.bet_cap.unwrap_or_default().0 != 0 {
        return Err("expected uncapped no-limit betting");
    }
    let mut ids = Vec::with_capacity(h.players.len());
    let mut players = Vec::<Player>::new();
    for raw in &h.players {
        let p: Seat = at.decode(raw.get())?;
        if !(1..=h.table_size).contains(&p.seat)
            || !label(&p.name)
            || players
                .iter()
                .any(|other| other.seat == p.seat || other.name == p.name)
            || ids.iter().any(|&(id, _)| id == p.id)
        {
            return Err("invalid or duplicate player ID, name or seat");
        }
        let stack = i64::from(p.starting_stack.0);
        // Only heads-up play allows stack exhaustion in the ledger. Exclude
        // short blind posts there too, while allowing exact full-blind all-ins.
        if h.players.len() == 2 {
            let blind = if p.seat == h.dealer_seat { sb } else { bb };
            if stack < blind {
                return Err("both seats must cover their full blind");
            }
        } else if stack == 0 {
            return Err("empty stack");
        }
        ids.push((p.id, p.seat));
        players.push(Player {
            seat: p.seat,
            name: p.name,
            stack,
            cards: None,
            folded_on: None,
            disclosure: Disclosure::Unreported,
            invested: 0,
            collected: 0,
        });
    }
    players.sort_by_key(|p| p.seat);
    let mut hand = Hand {
        table: h.table_name.clone(),
        button: h.dealer_seat,
        currency: "USD",
        small_blind: sb,
        big_blind: bb,
        players,
        hero: None,
        streets: Vec::new(),
        showdown: Showdown::None,
        total_pot: 0,
        rake: 0,
        jackpot_fee: 0,
        hero_net: None,
    };
    let mut source = Reader {
        at,
        ids,
        hero: h.hero_player_id,
        rounds: &h.rounds,
        actions: Vec::new().into_iter().enumerate(),
        base: None,
        known: 0,
    };
    source.round(0, "Preflop", 0)?;
    hand.play_with(&mut source, all_ins)?;
    source.finish(&mut hand, h.pot)?;
    Ok(hand)
}

struct Reader<'a, 'b> {
    at: &'b mut Location<'a>,
    ids: Vec<(u32, u8)>,
    hero: Option<u32>,
    rounds: &'b [Raw<'a>],
    actions: std::iter::Enumerate<std::vec::IntoIter<Raw<'a>>>,
    base: Option<u32>,
    known: u64,
}

impl<'a> Reader<'a, '_> {
    fn seat(&self, id: u32) -> Parsed<u8> {
        self.ids
            .iter()
            .find(|p| p.0 == id)
            .map(|p| p.1)
            .ok_or("unknown player ID")
    }

    fn player<'p>(&self, players: &'p mut [Player], id: u32) -> Parsed<&'p mut Player> {
        let seat = self.seat(id)?;
        players
            .iter_mut()
            .find(|p| p.seat == seat)
            .ok_or("unknown seat")
    }

    fn round(&mut self, id: u8, name: &str, count: usize) -> Parsed<Vec<String>> {
        self.end_round()?;
        let raw = self
            .rounds
            .split_off_first()
            .ok_or("missing betting round")?;
        let r: Round = self.at.decode(raw.get())?;
        let cards = r.cards.unwrap_or_default();
        if r.id != id || r.street != name || cards.len() != count {
            return Err("incorrect round order or board growth");
        }
        if r.actions.len() > 64 {
            return Err("more than 64 actions on one street");
        }
        self.actions = r.actions.into_iter().enumerate();
        for card in &cards {
            self.card(card)?;
        }
        Ok(cards)
    }

    fn end_round(&mut self) -> Parsed<()> {
        if let Some((_, raw)) = self.actions.next() {
            self.at.decode::<Event>(raw.get())?;
            return Err("extra action after betting closed");
        }
        Ok(())
    }

    fn event(&mut self) -> Parsed<Event> {
        let (index, raw) = self.actions.next().ok_or("missing OHH action")?;
        let event: Event = self.at.decode(raw.get())?;
        // The spec starts at zero. Also accept consistently one-based exports.
        let first = *self.base.get_or_insert(event.action_number);
        if first > 1 || event.action_number != first + index as u32 {
            return Err("expected consecutive action numbers within each round");
        }
        Ok(event)
    }

    fn card(&mut self, card: &str) -> Parsed<()> {
        let [rank, suit] = card.as_bytes() else {
            return Err("invalid Holdem card");
        };
        if !b"23456789TJQKA".contains(rank) || !b"cdhs".contains(suit) {
            return Err("invalid Holdem card");
        }
        let id = chop_solver::cards::parse_card(card).map_err(|_| "invalid Holdem card")?;
        let mask = 1u64 << id;
        if self.known & mask != 0 {
            return Err("duplicate card");
        }
        self.known |= mask;
        Ok(())
    }

    fn disclose(&mut self, player: &mut Player, a: Event) -> Parsed<()> {
        if a.is_allin == Some(true) || a.amount.unwrap_or_default().0 != 0 {
            return Err("card action cannot move chips");
        }
        if a.action == "Mucks Cards" && a.cards.is_none() {
            return Ok(());
        }
        let cards = a.cards.ok_or("expected two hole cards")?;
        if let Some([x, y]) = &player.cards {
            if !(x == &cards[0] && y == &cards[1] || x == &cards[1] && y == &cards[0]) {
                return Err("conflicting hole cards");
            }
        } else {
            self.card(&cards[0])?;
            self.card(&cards[1])?;
            player.cards = Some(cards);
        }
        Ok(())
    }

    fn finish(&mut self, h: &mut Hand, pot: Raw<'a>) -> Parsed<()> {
        self.end_round()?;
        let live = h.players.iter().filter(|p| p.folded_on.is_none()).count();
        let showdown = live > 1;
        if showdown && !self.rounds.is_empty() {
            self.round(4, "Showdown", 0)?;
            while self.actions.len() > 0 {
                let a = self.event()?;
                let p = self.player(&mut h.players, a.player_id)?;
                if p.folded_on.is_some() {
                    return Err("folded player at showdown");
                }
                if p.disclosure != Disclosure::Unreported {
                    return Err("duplicate disclosure");
                }
                p.disclosure = match a.action.as_str() {
                    "Shows Cards" => Disclosure::Shown,
                    "Mucks Cards" => Disclosure::Mucked,
                    _ => return Err("unsupported showdown action"),
                };
                self.disclose(p, a)?;
            }
        }
        if !self.rounds.is_empty() {
            return Err("unexpected round after play");
        }
        let pot: Pot = self.at.decode(pot.get())?;
        if pot.number != 0
            || i64::from(pot.amount.0) != h.total_pot
            || !(1..=h.players.len()).contains(&pot.player_wins.len())
        {
            return Err(if h.players.len() == 2 {
                "expected one gross pot matching play and one or two winners"
            } else {
                "expected one gross pot matching play and eligible winners"
            });
        }
        h.rake = i64::from(pot.rake.unwrap_or_default().0);
        for raw in pot.player_wins {
            let win: Win = self.at.decode(raw.get())?;
            let p = self.player(&mut h.players, win.player_id)?;
            if p.folded_on.is_some()
                || p.disclosure == Disclosure::Mucked
                || p.collected != 0
                || win.win_amount.0 == 0
            {
                return Err("ineligible or duplicate collection");
            }
            p.collected = i64::from(win.win_amount.0);
        }
        let mut awards = h.players.iter().map(|p| p.collected).filter(|&n| n > 0);
        if awards.clone().sum::<i64>() != h.net_pot() {
            return Err("collections and rake do not balance");
        }
        let least = awards.clone().min().ok_or("missing winner")?;
        if awards.any(|n| n - least > 1) {
            return Err("split awards must agree within one cent");
        }
        if showdown {
            h.showdown = settlement::showdown(h, Awards::Current)?;
        }
        h.hero_net = h
            .players
            .iter()
            .find(|p| Some(p.seat) == h.hero)
            .map(|p| p.collected - p.invested);
        Ok(())
    }
}

impl Source for Reader<'_, '_> {
    fn wager(&mut self, _: &Player, _: i64) -> Parsed<Play> {
        let a = self.event()?;
        if a.cards.is_some() {
            return Err("unexpected cards on betting action");
        }
        let debit = a.amount.unwrap_or_default().0;
        let amount = (debit > 0)
            .then_some(debit)
            .ok_or("expected a positive action debit");
        let wager = match a.action.as_str() {
            "Post SB" => Wager::SmallBlind(amount),
            "Post BB" => Wager::BigBlind(amount),
            "Call" => Wager::Call(amount),
            "Raise" => Wager::Raise(amount.map(|debit| Raise { debit, by: None })),
            "Bet" => Wager::Bet(amount),
            "Fold" if debit == 0 => Wager::Fold,
            "Check" if debit == 0 => Wager::Check,
            _ => return Err("unsupported OHH action or unexpected payment"),
        };
        Ok(Play {
            seat: self.seat(a.player_id)?,
            wager,
            all_in: a.is_allin,
        })
    }

    fn hole_cards(&mut self, players: &mut [Player]) -> Parsed<Option<u8>> {
        let Some(id) = self.hero else { return Ok(None) };
        let p = self.player(players, id)?;
        let a = self.event()?;
        if a.action != "Dealt Cards" || a.player_id != id {
            return Err("expected a private deal to the named hero after blinds");
        }
        self.disclose(p, a)?;
        Ok(Some(p.seat))
    }

    fn board(&mut self, street: Street, board: &mut Vec<String>, _pot: i64) -> Parsed<()> {
        board.extend(match street {
            Street::Flop => self.round(1, "Flop", 3)?,
            Street::Turn => self.round(2, "Turn", 1)?,
            Street::River => self.round(3, "River", 1)?,
            Street::Preflop => return Err("unexpected preflop board"),
        });
        Ok(())
    }

    // OHH omits returns. The ledger records the unique excess itself.
    fn refund(&mut self, _: &Player, _: i64) -> Parsed<()> {
        Ok(())
    }
    fn called_all_in(&mut self) -> Parsed<()> {
        self.end_round()
    }
    fn showdown(&mut self) -> Parsed<()> {
        self.end_round()
    }
}
