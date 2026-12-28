//! A small cash model in cents. No later action, board, payout or revealed cards enter the tree.
use crate::history::{Hand, Kind};
use wsolver::table::{Action, Game, Menu, Tree};

pub(crate) struct Model {
    pub game: Game,
    pub tree: Tree,
    pub node: usize,
    pub recorded: Action,
    pub to_call: u32,
}

fn ticks(amount: i64) -> Result<u32, &'static str> {
    amount
        .try_into()
        .map_err(|_| "Amount outside the Table chip limit.")
}

impl Model {
    /// Seats keep their order in the hand. The selected raise is visible in Review
    /// and supplies a menu size, but only earlier actions determine reach.
    pub fn new(hand: &Hand, index: usize) -> Result<Self, &'static str> {
        let [first, second] = hand.players.as_slice() else {
            return Err("The model needs two starting seats.");
        };
        let seats = [first.seat, second.seat];
        let position = |seat| seats.iter().position(|&s| s == seat).ok_or("Unknown seat.");
        let button = position(hand.button)?;
        let Some([small, big, line @ ..]) = hand.streets[0].actions.get(..=index) else {
            return Err("Choose a decision after both blinds.");
        };
        let selected = line.last().ok_or("Choose a decision after both blinds.")?;
        if hand.hero != Some(selected.seat) || selected.to_call.is_none() {
            return Err("Choose your own preflop action.");
        }
        if !matches!(small.kind, Kind::SmallBlind)
            || !matches!(big.kind, Kind::BigBlind)
            || small.seat != seats[button]
            || big.seat != seats[1 - button]
            || small.amount != hand.small_blind
            || big.amount != hand.big_blind
            || small.pot_before != 0
            || small.pot_after != small.amount
            || big.pot_before != small.amount
            || big.pot_after != small.amount + big.amount
        {
            return Err("The recorded blind posts do not match the button and stakes.");
        }

        let mut targets = line.iter().filter_map(|a| match a.kind {
            Kind::Raise { to } => Some(ticks(to)),
            _ => None,
        });
        let bb = ticks(big.amount)?;
        let mut raises = Vec::new();
        let mut previous = bb;
        for depth in 0..3 {
            let target = targets.next().transpose()?.or_else(|| {
                if depth < 2 {
                    previous
                        .checked_mul(3)
                        .filter(|&size| i64::from(size) <= first.stack.max(second.stack))
                } else {
                    None
                }
            });
            raises.push(Menu {
                to: target.into_iter().collect(),
                all_in: true,
            });
            if let Some(to) = target {
                previous = to;
            }
        }
        if targets.next().is_some() {
            return Err("This model allows at most three raises.");
        }
        let game = Game {
            stacks: vec![ticks(first.stack)?, ticks(second.stack)?],
            button,
            small_blind: ticks(small.amount)?,
            big_blind: bb,
            ante: 0,
            allow_limps: true,
            raises,
        };
        let tree = Tree::new(&game, 256)?;
        let mut node = tree.root();
        for (i, a) in line.iter().enumerate() {
            let seat = position(a.seat)?;
            let action = match a.kind {
                Kind::Call => Action::Call,
                Kind::Fold => Action::Fold,
                Kind::Check => Action::Check,
                Kind::Raise { to } => Action::RaiseTo(ticks(to)?),
                _ => return Err("Unexpected post or return in the betting line."),
            };
            let child = node.play(seat, action)?;
            let paid = node.bets()[seat];
            let price = node.bets()[1 - seat]
                .saturating_sub(paid)
                .min(game.stacks[seat] - paid);
            let payment = child.bets()[seat] - paid;
            if a.to_call != Some(i64::from(price))
                || a.amount != i64::from(payment)
                || a.pot_before != node.bets().iter().copied().map(i64::from).sum::<i64>()
                || a.pot_after != a.pot_before + a.amount
                || a.all_in != (payment > 0 && child.bets()[seat] == game.stacks[seat])
            {
                return Err("The price or payment differs from the record.");
            }
            if i + 1 == line.len() {
                return Ok(Self {
                    game,
                    node: node.index(),
                    recorded: action,
                    to_call: price,
                    tree,
                });
            }
            node = child;
        }
        Err("Missing action.")
    }
}
