use super::*;

impl Game {
    // Opening bet by this seat on the first street, including IP after
    // a check. Use the same cap, rounding and minimum as the tree.
    pub(crate) fn opening_bet(
        &self,
        seat: usize,
        percent: u8,
    ) -> Result<Option<u32>, &'static str> {
        self.validate()?;
        let stack = *self.stacks.get(seat).ok_or("unknown acting seat")?;
        if !(1..=100).contains(&percent) {
            return Err("use whole opening percentages from 1 to 100");
        }
        let by = amount(self.pot, stack, percent);
        Ok((by >= self.min_bet || by == stack).then_some(by))
    }

    fn round(&self, street: Street) -> &Round {
        match street {
            Street::Flop => &self.flop,
            Street::Turn => &self.turn,
            Street::River => &self.river,
        }
    }

    fn validate(&self) -> Result<(), &'static str> {
        if self.pot == 0 || self.min_bet == 0 || self.stacks.contains(&0) {
            return Err("pot, stacks and minimum bet must be positive ticks");
        }
        self.stacks
            .into_iter()
            .try_fold(self.pot, u32::checked_add)
            .ok_or("pot plus stacks exceeds u32 ticks")?;
        for round in [&self.flop, &self.turn, &self.river] {
            if usize::from(round.max_raises) > MAX_RAISES {
                return Err("at most eight raises per street");
            }
            for menu in round.open.iter().chain(&round.raise) {
                if menu.percent.len() > MAX_SIZES
                    || menu.percent.iter().any(|p| !(1..=100).contains(p))
                {
                    return Err("use up to four percentages from 1 to 100 per menu");
                }
            }
        }
        Ok(())
    }
}

pub(super) fn amount(pot: u32, stack: u32, percent: u8) -> u32 {
    ((u64::from(pot) * u64::from(percent) / 100) as u32).min(stack)
}

impl Menu {
    fn increments(&self, pot: u32, stack: u32, minimum: u32) -> impl Iterator<Item = u32> {
        let mut sizes = [0; MAX_SIZES + 1];
        for (size, &pct) in sizes.iter_mut().zip(&self.percent) {
            *size = amount(pot, stack, pct);
        }
        if self.all_in && stack <= pot {
            sizes[MAX_SIZES] = stack;
        }
        sizes.sort_unstable();
        sizes.into_iter().enumerate().filter_map(move |(i, size)| {
            let legal = size >= minimum || size == stack;
            (legal && (i == 0 || sizes[i - 1] != size)).then_some(size)
        })
    }
}

fn next(street: Street) -> Option<Street> {
    match street {
        Street::Flop => Some(Street::Turn),
        Street::Turn => Some(Street::River),
        Street::River => None,
    }
}

impl State {
    fn advance(&mut self, game: &Game, mut street: Option<Street>) {
        self.kind = Kind::Showdown;
        if (0..2).any(|i| self.paid[i] == game.stacks[i]) {
            return;
        }
        while let Some(s) = street {
            if game
                .round(s)
                .open
                .iter()
                .any(|m| m.all_in || !m.percent.is_empty())
            {
                self.street = s;
                self.bets = [0; 2];
                self.minimum = game.min_bet;
                self.raises = 0;
                self.kind = Kind::Decision(0);
                return;
            }
            street = next(s);
        }
    }

    fn after(mut self, game: &Game, seat: usize, action: Action) -> Self {
        self.kind = Kind::Decision(1 - seat);
        match action {
            Action::Check if seat == 0 => {}
            Action::Check => self.advance(game, next(self.street)),
            Action::Fold => self.kind = Kind::Fold { folder: seat },
            Action::Call(cost) => {
                self.paid[seat] += cost;
                self.bets[seat] += cost;
                self.advance(game, next(self.street));
            }
            Action::Bet(to) | Action::RaiseTo(to) => {
                self.paid[seat] += to - self.bets[seat];
                self.minimum = to - self.bets[1 - seat];
                self.bets[seat] = to;
                self.raises += u8::from(matches!(action, Action::RaiseTo(_)));
            }
        }
        self
    }

    fn actions(self, game: &Game, seat: usize) -> impl Iterator<Item = Action> {
        let round = game.round(self.street);
        let other = 1 - seat;
        let price = self.bets[other];
        let behind = game.stacks[seat] - self.paid[seat];
        let call = (price - self.bets[seat]).min(behind);
        let (passive, menu) = if price == 0 {
            ([Some(Action::Check), None], Some(&round.open[seat]))
        } else {
            let can_raise = self.raises < round.max_raises
                && self.paid[other] < game.stacks[other]
                && behind > call;
            (
                [Some(Action::Fold), Some(Action::Call(call))],
                can_raise.then_some(&round.raise[seat]),
            )
        };
        let sizes = menu.into_iter().flat_map(move |m| {
            m.increments(
                game.pot + self.paid.iter().sum::<u32>() + call,
                behind - call,
                self.minimum,
            )
        });
        passive.into_iter().flatten().chain(sizes.map(move |by| {
            if price == 0 {
                Action::Bet(by)
            } else {
                Action::RaiseTo(price + by)
            }
        }))
    }
}

impl Tree {
    /// Validate all menus, including unused streets, before expanding the tree.
    /// Pot plus both stacks must fit u32. The budget includes root and terminals
    /// and must be in 1..=[MAX_NODES]. Each decision has at most seven edges.
    pub fn new(game: &Game, max_nodes: usize) -> Result<Self, &'static str> {
        if !(1..=MAX_NODES).contains(&max_nodes) {
            return Err("node budget must be between 1 and 262144");
        }
        game.validate()?;
        let mut state = State {
            street: game.start,
            kind: Kind::Showdown,
            paid: [0; 2],
            bets: [0; 2],
            minimum: game.min_bet,
            raises: 0,
        };
        state.advance(game, Some(game.start));
        let mut tree = Tree {
            pot: game.pot,
            stacks: game.stacks,
            nodes: vec![Entry {
                state,
                incoming: None,
                children: 0..0,
            }],
        };
        let mut i = 0;
        while i < tree.nodes.len() {
            let state = tree.nodes[i].state;
            if let Kind::Decision(seat) = state.kind {
                let first = tree.nodes.len();
                for action in state.actions(game, seat) {
                    let len = tree.nodes.len();
                    if len == max_nodes {
                        return Err("pot-limit tree exceeds node budget");
                    }
                    if len == tree.nodes.capacity() {
                        tree.nodes
                            .try_reserve_exact(len.min(max_nodes - len))
                            .map_err(|_| "cannot allocate pot-limit tree")?;
                    }
                    tree.nodes.push(Entry {
                        state: state.after(game, seat, action),
                        incoming: Some(action),
                        children: 0..0,
                    });
                }
                tree.nodes[i].children = first..tree.nodes.len();
            }
            i += 1;
        }
        Ok(tree)
    }
}
