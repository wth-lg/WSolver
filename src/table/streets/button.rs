use super::{Action, Entry, Game, Menu, Postflop, Tree};

pub(super) const FOLDS: [(usize, Action); 3] =
    [(0, Action::Fold), (1, Action::Fold), (2, Action::Fold)];

fn size(to: u32) -> Menu {
    Menu {
        to: vec![to],
        all_in: false,
    }
}

impl Tree {
    /// Six 100 bb cash stacks in UTG, HJ, CO, button, small blind and big blind
    /// order. Four ticks equal one big blind. The root follows three fixed folds.
    /// Keep all six private hands in the deal, including those folded seats.
    ///
    /// The button or small blind may open to 10 ticks. One reraise to 36 is
    /// allowed. No limping. On the flop, live seats may check or bet half the
    /// pot, then fold or call facing a bet. Turn and river check through.
    /// [Self::replay] starts with seat 3. The node budget counts only
    /// the 177 nodes from that decision onward, including terminals.
    pub fn button_and_blinds(max_nodes: usize) -> Result<Self, &'static str> {
        let game = Game {
            stacks: vec![400; 6],
            button: 3,
            small_blind: 2,
            big_blind: 4,
            ante: 0,
            raises: vec![size(10), size(36)],
            allow_limps: false,
        };
        // Enable the flop. Its opening size depends on the preflop payments.
        let post = Postflop {
            flop: vec![Menu::default()],
            ..Postflop::default()
        };
        Self::build(&game, &post, Entry::Button, max_nodes)
    }
}

// Deep stacks guarantee a matched price at the flop. Checks leave the pot
// unchanged, including the contributions of seats that folded preflop.
pub(super) fn half_pot(paid: &[u32]) -> Result<Postflop, &'static str> {
    let pot: u64 = paid.iter().copied().map(u64::from).sum();
    if !pot.is_multiple_of(2) {
        return Err("half the flop pot must be a whole number of ticks");
    }
    let bet = u32::try_from(pot / 2).map_err(|_| "flop bet exceeds tick range")?;
    Ok(Postflop {
        flop: vec![size(bet)],
        ..Postflop::default()
    })
}
