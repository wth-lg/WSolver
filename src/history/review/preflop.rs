//! A small cash model in cents. Only the separate flop receipt reads beyond the selected action.
mod reach;

use crate::history::{self, Hand, Kind, Street};
use wsolver::table::{Action, Game, Menu, Node, Tree};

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
        if first.seat == second.seat {
            return Err("The two starting seats must be different.");
        }
        let position = |seat| seats.iter().position(|&s| s == seat).ok_or("Unknown seat.");
        let button = position(hand.button)?;
        let Some([small, big, line @ ..]) =
            hand.streets.first().and_then(|s| s.actions.get(..=index))
        else {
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
            let (action, child, price) = play(&game, node, seat, a)?;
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

    /// Replay the complete public line in the already priced tree. A later raise
    /// outside its menu must never enlarge the tree used to price the decision.
    pub fn flop(&self, hand: &Hand) -> Result<Flop, &'static str> {
        let [a, b] = hand.players.as_slice() else {
            return Err("The flop needs exactly two starting seats.");
        };
        let seats = [a.seat, b.seat];
        let pre = hand.streets.first().ok_or("Missing preflop record.")?;
        if pre.street != Street::Preflop
            || seats[self.game.button] != hand.button
            || [ticks(a.stack)?, ticks(b.stack)?] != self.game.stacks.as_slice()
            || ticks(hand.big_blind)? != self.game.big_blind
            || ticks(hand.small_blind)? != self.game.small_blind
        {
            return Err("The starting seats or stakes changed.");
        }
        let mut node = self.tree.root();
        let mut line = Vec::new();
        let mut selected = false;
        for action in pre.actions.iter().skip(2) {
            let seat = seats
                .iter()
                .position(|&s| s == action.seat)
                .ok_or("Unknown seat.")?;
            let (choice, child, _) = play(&self.game, node, seat, action).map_err(
                |_| "The recorded line does not fit this menu. Try pricing a later decision.",
            )?;
            if node.index() == self.node {
                selected = choice == self.recorded && hand.hero == Some(action.seat);
            }
            if choice == Action::Fold {
                return Err("A fold ended the hand before the flop.");
            }
            if action.all_in {
                return Err("An all-in leaves no flop betting to study.");
            }
            line.push((node.index(), seat, choice));
            node = child;
        }
        if !selected || node.actor().is_some() || node.live_mask() != 3 {
            return Err("The recorded line must include this decision and close preflop betting.");
        }
        let flop = hand
            .streets
            .get(1)
            .filter(|f| f.street == Street::Flop && f.board.len() == 3)
            .ok_or("No complete flop in this hand.")?;
        let pot = node.bets().iter().copied().map(i64::from).sum::<i64>();
        if pre.pot_end != pot || flop.pot_start != pot || node.bets()[0] != node.bets()[1] {
            return Err("The recorded flop pot differs from the payments.");
        }
        let behind = std::array::from_fn(|i| self.game.stacks[i] - node.bets()[i]);
        if behind.contains(&0) {
            return Err("Both players need chips to bet on the flop.");
        }
        let blind = hand.big_blind;
        let to_bb = |amount: i64| {
            let bb = amount as f64 / blind as f64;
            super::exact(bb, blind)
                .then_some(bb as f32)
                .ok_or("Study cannot preserve these amounts to the cent.")
        };
        Ok(Flop {
            pot_bb: to_bb(pot)?,
            stack_bb: to_bb(i64::from(behind[0].min(behind[1])))?,
            board: flop.board.join(" "),
            line,
            behind,
            pot,
        })
    }
}

#[derive(Clone)]
pub(crate) struct Flop {
    pub board: String,
    pub line: Vec<(usize, usize, Action)>,
    pub behind: [u32; 2],
    pub pot: i64,
    pub pot_bb: f32,
    pub stack_bb: f32,
}

fn play<'a>(
    game: &Game,
    node: Node<'a>,
    seat: usize,
    a: &history::Action,
) -> Result<(Action, Node<'a>, u32), &'static str> {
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

    Ok((action, child, price))
}
