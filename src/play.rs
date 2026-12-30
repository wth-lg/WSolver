//! One local heads-up practice hand. Keep the seed and [Hand] private.
//! [Hand::view] is safe to display. Only a committed choice returns a [Grade].
//! Later streets are fresh solves of the public reached ranges.

pub mod fresh;
mod opponent;
mod random;
pub mod retry;

use crate::{
    Stop,
    navigation::{Action, Choice, Method, Next, Solved, Tree},
};
use chop_solver::{
    cards::{Card, parse_board},
    eval::evaluate,
    solve::ComboReport,
};
pub(crate) use random::Random;
use std::{cmp::Ordering, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Loss,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Hero,
    Opponent,
    /// Move the hand to a background worker before calling [Hand::advance].
    NextStreet,
    Fold {
        folder: usize,
    },
    Showdown {
        opponent: [Card; 2],
        outcome: Outcome,
    },
    /// Terminal. Do not retry with another hand or card.
    Stopped(&'static str),
}

#[derive(Debug)]
pub struct Played {
    /// Number of public cards when the action was taken.
    pub board_len: usize,
    pub player: usize,
    pub key: String,
    /// Amounts are street totals, including any earlier bets by this seat.
    pub action: Action,
}

#[derive(Debug)]
pub struct View<'a> {
    pub phase: Phase,
    /// Seat 0 acts first on each street. Seat 1 is in position.
    pub hero: usize,
    pub cards: [Card; 2],
    pub board: &'a [Card],
    pub history: &'a [Played],
    /// Pot and stacks before awarding any chips.
    pub pot: f32,
    pub behind: [f32; 2],
    /// Additional chips for the acting seat to call, zero otherwise.
    pub price: f32,
    /// Exact tree choices, only on the player's turn.
    pub choices: &'a [Choice],
}

/// Model values in chips from this street's start, independent of the runout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grade {
    pub chosen_ev: f32,
    pub best_ev: f32,
    pub loss: f32,
}

/// A single private deal. Use [Self::view] for display and diagnostics.
pub struct Hand {
    solved: Arc<Solved>,
    index: usize,
    hero: usize,
    against_lock: bool,
    holes: [[Card; 2]; 2],
    rows: [usize; 2],
    random: Random,
    board: Vec<Card>,
    history: Vec<Played>,
    paid: [f32; 2],
    phase: Phase,
}

fn check_target(solved: &Solved) -> Result<(), &'static str> {
    solved.require_free_frequency()?;
    let report = solved.solution();
    let target = f64::from(solved.tree().spot().target_exploitability);
    if report.stopped != Stop::Target || !(0.0..=target).contains(&report.exploitability_pct) {
        return Err("The solve missed its accuracy target. No grade is available.");
    }
    Ok(())
}

fn solve_like(parent: &Solved, spot: crate::Spot) -> Result<Solved, &'static str> {
    let solved = Tree::new(spot)
        .and_then(|tree| match parent.method() {
            Method::Native => tree.solve(),
            Method::Compact(info) => {
                tree.solve_compact(info.schedule, info.requested, &false.into(), |_| {})
            }
        })
        .map_err(|_| "Cannot solve this board. Check solve limits and range precision.")?;
    check_target(&solved)?;
    Ok(solved)
}

impl Hand {
    /// Start at a reached decision without solving again. Deal the actor from
    /// the legal marginal, then use only compatible own reach for the other seat.
    pub fn new(solved: Arc<Solved>, index: usize, seed: u64) -> Result<Self, &'static str> {
        Self::deal(solved, index, seed, false)
    }

    /// Take the seat opposite the locks from the start of a target-met,
    /// unraked river solve. Each seat must have one bet size and no raises.
    /// Lock one or both decisions of the same seat. Each locked decision
    /// needs a live locked hand. An opening opponent acts via [Self::advance].
    /// Grades use this solve's reported play, including later learner choices.
    pub fn against_locked_opponent(solved: Arc<Solved>, seed: u64) -> Result<Self, &'static str> {
        Self::deal(solved, 0, seed, true)
    }

    fn deal(
        solved: Arc<Solved>,
        index: usize,
        seed: u64,
        against_lock: bool,
    ) -> Result<Self, &'static str> {
        check_target(&solved)?;
        let d = solved
            .distribution(index)
            .map_err(|_| "Invalid decision or deal weights.")?
            .ok_or("No legal deal reaches this decision.")?;
        let board =
            parse_board(&solved.tree().spot().board).map_err(|_| "Invalid public board.")?;
        let actor = d.decision.player;
        let hero = if against_lock {
            1 - opponent::seat(&solved, &board, &d)?
        } else {
            actor
        };
        let mut random = Random(seed);
        let mut rows = [0; 2];
        rows[actor] = opponent::pick(
            &mut random,
            d.hands[actor].iter().map(|h| h.probability),
            against_lock,
        )?;
        let own = &d.hands[actor][rows[actor]].combo;
        rows[1 - actor] = opponent::pick(
            &mut random,
            d.hands[1 - actor]
                .iter()
                .map(|h| if h.combo.overlaps(own) { 0. } else { h.reach }),
            against_lock,
        )?;
        let holes = std::array::from_fn(|p| d.hands[p][rows[p]].combo.cards);
        let mut hand = Self {
            solved: Arc::clone(&solved),
            index: 0,
            hero,
            against_lock,
            holes,
            rows,
            random,
            board,
            history: Vec::with_capacity(d.decision.line.len()),
            paid: [0.; 2],
            phase: Phase::Hero,
        };
        for key in &d.decision.line {
            let column = solved.tree().decisions()[hand.index]
                .choice(key)
                .map_err(|_| "Invalid starting line.")?
                .column;
            let Next::Decision(next) = hand.record(column) else {
                return Err("The starting line is terminal.");
            };
            hand.index = next;
        }
        hand.enter(index)?;
        Ok(hand)
    }

    pub fn view(&self) -> View<'_> {
        let tree = self.solved.tree();
        let node = &tree.decisions()[self.index];
        let spot = tree.spot();
        let price = if matches!(self.phase, Phase::Hero | Phase::Opponent) {
            self.paid[1 - node.player] - self.paid[node.player]
        } else {
            0.
        };
        View {
            phase: self.phase,
            hero: self.hero,
            cards: self.holes[self.hero],
            board: &self.board,
            history: &self.history,
            pot: spot.pot + self.paid[0] + self.paid[1],
            behind: self.paid.map(|amount| spot.stack - amount),
            price,
            choices: if self.phase == Phase::Hero {
                &node.choices
            } else {
                &[]
            },
        }
    }

    // A zero-reach native row can have a fallback strategy. Never play it.
    fn enter(&mut self, index: usize) -> Result<(), &'static str> {
        self.index = index;
        let node = &self.solved.solution().nodes[index];
        let row = self.current();
        if !(row.reach > 0. && node.opponent_reach > 0.)
            || row.ev.iter().any(|v| !v.is_some_and(f32::is_finite))
            || row.strategy.iter().any(|p| !p.is_finite() || *p < 0.)
        {
            if self.against_lock {
                return Err(opponent::unavailable(
                    &self.solved,
                    index,
                    self.rows[node.player],
                ));
            }
            return Err("No usable strategy or action values at this decision.");
        }
        self.phase = if node.player == self.hero {
            Phase::Hero
        } else {
            Phase::Opponent
        };
        Ok(())
    }

    /// Commit an exact key from the current view. A valid choice can earn
    /// feedback even if it leaves no supported continuation.
    pub fn choose(&mut self, key: &str) -> Result<Grade, &'static str> {
        if self.phase != Phase::Hero {
            return Err("It is not your turn.");
        }
        let node = &self.solved.tree().decisions()[self.index];
        let column = node
            .choice(key)
            .map_err(|_| "Choose an action shown at this decision.")?
            .column;
        let values = &self.current().ev;
        let chosen_ev = values[column].ok_or("Missing action value.")?;
        let best_ev = values.iter().flatten().copied().fold(chosen_ev, f32::max);
        if let Err(reason) = self.play(column) {
            self.phase = Phase::Stopped(reason);
        }
        Ok(Grade {
            chosen_ev,
            best_ev,
            loss: best_ev - chosen_ev,
        })
    }

    /// Take one opponent action or deal and solve one street. The latter
    /// runs synchronously with the original spot's limits. Check [View::phase]
    /// after each step. A failed continuation ends this hand without a redraw.
    pub fn advance(&mut self) -> Result<(), &'static str> {
        let result = match self.phase {
            Phase::Opponent => {
                let node = &self.solved.solution().nodes[self.index];
                let row = &node.combos[self.rows[node.player]];
                opponent::pick(
                    &mut self.random,
                    row.strategy.iter().copied().map(f64::from),
                    self.against_lock,
                )
                .and_then(|i| self.play(i))
            }
            Phase::NextStreet => self.next_street(),
            _ => return Err("No opponent action or new street is pending."),
        };
        if let Err(reason) = result {
            self.phase = Phase::Stopped(reason);
        }
        result
    }

    fn record(&mut self, column: usize) -> Next {
        let node = &self.solved.tree().decisions()[self.index];
        let choice = &node.choices[column];
        self.paid[node.player] = choice.action.amount;
        self.history.push(Played {
            board_len: self.board.len(),
            player: node.player,
            key: choice.key.clone(),
            action: choice.action,
        });
        choice.next
    }

    fn current(&self) -> &ComboReport {
        let node = &self.solved.solution().nodes[self.index];
        &node.combos[self.rows[node.player]]
    }

    fn play(&mut self, column: usize) -> Result<(), &'static str> {
        let row = self.current();
        // A learner deviation can still face a supported opponent row.
        // enter checks that row and any later learner decision independently.
        let deviation =
            self.against_lock && self.phase == Phase::Hero && row.strategy[column] == 0.;
        let supported = deviation || row.reach * row.strategy[column] > 0.;
        let next = self.record(column);
        match next {
            Next::Fold => {
                self.phase = Phase::Fold {
                    folder: self.solved.tree().decisions()[self.index].player,
                };
                Ok(())
            }
            Next::Showdown => self.showdown(),
            _ if !supported && self.against_lock => {
                Err("This action's reach is too small for the solve's precision.")
            }
            _ if !supported => {
                Err("The model has no continuation for this hand after that choice.")
            }
            Next::Decision(index) => self.enter(index),
            Next::Deal { .. } => {
                self.phase = Phase::NextStreet;
                Ok(())
            }
        }
    }

    fn next_street(&mut self) -> Result<(), &'static str> {
        let line: Vec<_> = self
            .history
            .iter()
            .filter(|a| a.board_len == self.board.len())
            .map(|a| &a.key)
            .collect();
        let card = self.random.card(&self.board, &self.holes)?;
        self.board.push(card);
        let spot = self
            .solved
            .next_spot(&line, card)
            .map_err(|_| "No usable reached ranges for this line and card.")?;
        let solved = solve_like(&self.solved, spot)?;
        let root = solved
            .distribution(0)
            .map_err(|_| "Invalid reached ranges.")?
            .ok_or("No legal deals on this street.")?;
        // Native rows stay in seat order within a solve. Filtering a new card
        // can move a hand to a different row, so remap both seats by cards.
        for (p, hands) in root.hands.iter().enumerate() {
            let [a, b] = self.holes[p];
            self.rows[p] = hands
                .iter()
                .position(|h| h.probability > 0. && h.combo.holds(a) && h.combo.holds(b))
                .ok_or("The fixed deal is unavailable in the new solve.")?;
        }
        self.solved = Arc::new(solved);
        self.paid = [0.; 2];
        self.enter(0)
    }

    fn showdown(&mut self) -> Result<(), &'static str> {
        while self.board.len() < 5 {
            self.board.push(self.random.card(&self.board, &self.holes)?);
        }
        let score = |[a, b]: [Card; 2]| {
            let mut cards = [a, b, 0, 0, 0, 0, 0];
            cards[2..].copy_from_slice(&self.board);
            evaluate(&cards)
        };
        let opponent = self.holes[1 - self.hero];
        let outcome = match score(self.holes[self.hero]).cmp(&score(opponent)) {
            Ordering::Greater => Outcome::Win,
            Ordering::Equal => Outcome::Split,
            Ordering::Less => Outcome::Loss,
        };
        self.phase = Phase::Showdown { opponent, outcome };
        Ok(())
    }
}

#[test]
fn raised_turn_keeps_the_deal_and_solves_both_public_ranges() {
    let spot = crate::from_json(
        br#"{
        "board":"Qs 9h 4d 2c", "pot":10, "stack":40,
        "oop_range":"AsAd:0.5,8d8h", "ip_range":"AhAc,TsTd:0.5",
        "turn":{"bet":[50],"raise":[50],"allin":false}, "raise_cap":1,
        "river":{"bet":[],"allin":false},
        "target_exploitability":1,"max_iterations":20,"threads":1,
        "locks":[
            {"line":[],"strategy":{"bet:5":1}},
            {"line":["bet:5"],"strategy":{"raise:15":1}}
        ]
    }"#,
    )
    .unwrap();
    let solved = Arc::new(Tree::new(spot).unwrap().solve().unwrap());
    let line = ["bet:5", "raise:15", "call"];
    let index = solved.tree().decision(&line[..2]).unwrap().index;
    let mut hand = Hand::new(Arc::clone(&solved), index, 42).unwrap();
    let holes = hand.holes;
    let v = hand.view();
    assert_eq!((v.pot, v.price, v.behind), (30., 10., [35., 25.]));
    hand.choose("call").unwrap();
    hand.advance().unwrap();
    let expected = solved.next_spot(&line, hand.view().board[4]).unwrap();
    let river = hand.solved.tree().spot();
    assert_eq!(river.oop_range, expected.oop_range);
    assert_eq!(river.ip_range, expected.ip_range);
    assert_eq!(hand.view().pot, 40.);
    hand.choose("check").unwrap();
    hand.advance().unwrap();
    assert_eq!(hand.view().cards, holes[0]);
    assert!(matches!(hand.view().phase, Phase::Showdown{opponent,..} if opponent==holes[1]));
}

#[test]
fn compact_continuation_keeps_both_hands_and_requested_method() {
    use crate::postflop::{sharing::Mode, update::Schedule};
    let spot = crate::from_json(
        br#"{
        "board":"Qs 9h 4d 2c", "pot":10, "stack":40,
        "oop_range":"AsAd:0.5,8d8h", "ip_range":"AhAc",
        "turn":{"bet":[],"allin":false}, "river":{"bet":[],"allin":false},
        "target_exploitability":1,"max_iterations":20,"threads":1
    }"#,
    )
    .unwrap();
    let solved = Tree::new(spot)
        .unwrap()
        .solve_compact(Schedule::Hs15, Mode::Suits, &false.into(), |_| {})
        .unwrap();
    let mut hand = Hand::new(Arc::new(solved), 0, 42).unwrap();
    let holes = hand.holes;
    hand.choose("check").unwrap();
    hand.advance().unwrap();
    hand.advance().unwrap();
    assert!(matches!(hand.solved.method(), Method::Compact(info)
        if matches!(info.schedule, crate::postflop::update::Method::Standard(Schedule::Hs15))
            && info.requested == Mode::Suits));
    hand.choose("check").unwrap();
    hand.advance().unwrap();
    assert_eq!(hand.view().cards, holes[0]);
    assert!(matches!(hand.view().phase, Phase::Showdown{opponent,..} if opponent == holes[1]));
}
