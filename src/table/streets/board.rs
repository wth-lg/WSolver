use super::{Entry, Game, MAX_SEATS, Position, Postflop, Sizes, State, Street, Tree};

/// A new betting round with a common pot and no outstanding bets.
/// All listed seats are eligible for the whole starting pot. A zero stack is
/// already all-in. Use a full betting history for pre-existing side pots.
#[derive(Clone, Debug)]
pub struct Start {
    pub street: Street,
    pub button: usize,
    pub stacks: Vec<u32>,
    pub pot: u32,
    /// Minimum opening wager, except for a short all-in.
    pub min_bet: u32,
}

impl Tree {
    /// Start directly on a flop, turn or river. Use the same tick for every
    /// amount. The button acts last. Omit menus before the starting street.
    /// Empty streets check through, including a fully forced runout.
    ///
    /// ```
    /// use wsolver::table::{Action::*, Menu, streets::{Start, Street, Tree, Postflop}};
    /// let start = Start {
    ///     street: Street::Flop, button: 2, stacks: vec![20, 3, 20],
    ///     pot: 12, min_bet: 1,
    /// };
    /// let menus = Postflop {
    ///     flop: vec![Menu { to: vec![6], all_in: false }],
    ///     ..Default::default()
    /// };
    /// let tree = Tree::from_board(start, &menus, 100)?;
    /// let end = tree.replay(&[(0, RaiseTo(6)), (1, Call), (2, Call)])?;
    /// // Seat 1 wins the main pot of 21. Seat 2 wins the side pot of 6.
    /// assert_eq!(&end.settle(&[1, 3, 2])?.net[..3], &[-6, 18, 0]);
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn from_board(
        start: Start,
        post: &Postflop,
        max_nodes: usize,
    ) -> Result<Self, &'static str> {
        Self::board(start, post, None, max_nodes)
    }

    pub(super) fn board(
        start: Start,
        post: &Postflop,
        sizes: Option<&Sizes>,
        max_nodes: usize,
    ) -> Result<Self, &'static str> {
        let n = start.stacks.len();
        if !(2..=MAX_SEATS).contains(&n) || start.button >= n {
            return Err("expected 2–9 seats and a button at the table");
        }
        if start.street == Street::Preflop || start.pot == 0 || start.min_bet == 0 {
            return Err("use a flop, turn or river with a positive pot and minimum bet");
        }
        if post
            .rounds()
            .iter()
            .any(|(street, levels)| *street < start.street && !levels.is_empty())
        {
            return Err("remove menus before the starting street");
        }
        // Only the big blind's role as the minimum bet applies after the deal.
        let game = Game {
            button: start.button,
            stacks: start.stacks,
            big_blind: start.min_bet,
            small_blind: 0,
            ante: 0,
            raises: vec![],
            allow_limps: true,
        };
        Self::build(
            &game,
            post,
            Entry::Board(start.street, start.pot, sizes),
            max_nodes,
        )
    }

    /// Common chips already in the pot before the payments in [super::Node::committed].
    pub fn starting_pot(&self) -> u32 {
        self.starting_pot
    }
}

pub(super) fn root(game: &Game, post: &Postflop, street: Street) -> Position {
    let mut root = Position {
        round: State {
            bets: [0; MAX_SEATS],
            live: (1 << game.stacks.len()) - 1,
            active: game
                .stacks
                .iter()
                .enumerate()
                .fold(0, |bits, (i, &s)| bits | (u16::from(s > 0) << i)),
            acted: 0,
            price: 0,
            min_raise: game.big_blind,
            depth: 0,
            actor: None,
            incoming: None,
            first: 0,
            count: 0,
        },
        committed: [0; MAX_SEATS],
        street: Street::Preflop,
    };
    root.next_round(game, post);
    root.street = root.street.max(street);
    root
}
