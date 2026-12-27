//! Observations at the time of each choice. A decision contains neither
//! showdown data nor a range or strategy for either player.
use super::{Frame, Hand, Kind, Player, Street};
use chop_solver::tree::Kind as ActionKind;
use serde::Serialize;

#[derive(Debug, Default, Serialize)]
pub struct Review {
    pub decisions: Vec<Decision>,
    pub omissions: Vec<Omission>,
}

#[derive(Debug, Serialize)]
pub struct Omission {
    pub street: Street,
    pub reason: Reason,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    NoPostflop,
    NoDealtHero,
    HeroFolded,
    MultiwayAtStreetStart,
    EffectiveAllIn,
    RaiseLimit,
}

#[derive(Debug, Serialize)]
pub struct Decision {
    pub street: Street,
    pub board: Vec<String>,
    pub pot_start_bb: f64,
    /// Smaller stack behind before any action on this street.
    pub stack_start_bb: f64,
    pub oop: Seat,
    pub ip: Seat,
    pub hero: Position,
    pub hero_cards: [String; 2],
    /// Prior actions on this street only. Its length is the action index in the frame.
    pub line: Vec<Observed>,
    pub pot_before_bb: f64,
    pub observed: Observed,
}

#[derive(Debug, Serialize)]
pub struct Seat {
    pub seat: u8,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Oop,
    Ip,
}

#[derive(Clone, Debug, Serialize)]
pub struct Observed {
    pub seat: u8,
    pub kind: ActionKind,
    pub to_call_bb: f64,
    /// New chips paid by this action.
    pub amount_bb: f64,
    /// Total paid by this seat on this street, as used by solver actions.
    pub to_bb: f64,
}

impl Review {
    pub(super) fn from_hand(hand: &Hand) -> Self {
        let mut review = Self::default();
        if hand.streets.len() == 1 {
            review.omissions.push(Omission {
                street: Street::Preflop,
                reason: Reason::NoPostflop,
            });
            return review;
        }
        // Keep folded money in the pot, but remove folded seats from the next street.
        let mut live: Vec<_> = hand.players.iter().map(|p| (p, p.stack)).collect();
        live.sort_by_key(|(p, _)| (p.seat <= hand.button, p.seat));
        for frame in &hand.streets {
            if frame.street != Street::Preflop
                && let Err(reason) = review.street(hand, frame, &live)
            {
                review.omissions.push(Omission {
                    street: frame.street,
                    reason,
                });
            }
            for (p, stack) in &mut live {
                *stack -= frame
                    .actions
                    .iter()
                    .filter(|a| a.seat == p.seat)
                    .map(|a| a.amount)
                    .sum::<i64>();
            }
            live.retain(|(p, _)| p.folded_on != Some(frame.street));
        }
        review
    }

    fn street(
        &mut self,
        hand: &Hand,
        frame: &Frame,
        live: &[(&Player, i64)],
    ) -> Result<(), Reason> {
        let seat = hand.hero.ok_or(Reason::NoDealtHero)?;
        let hero = live
            .iter()
            .find(|(p, _)| p.seat == seat)
            .ok_or(Reason::HeroFolded)?
            .0;
        let cards = hero.cards.as_ref().ok_or(Reason::NoDealtHero)?;
        let &[(oop, first), (ip, second)] = live else {
            return Err(Reason::MultiwayAtStreetStart);
        };
        let stack = first.min(second);
        let bb = |cents: i64| cents as f64 / hand.big_blind as f64;
        let identity = |p: &Player| Seat {
            seat: p.seat,
            name: p.name.clone(),
        };
        let mut paid = [0; 2];
        let mut raises = 0;
        let mut line = Vec::new();
        for action in &frame.actions {
            let kind = match action.kind {
                Kind::Check => ActionKind::Check,
                Kind::Call => ActionKind::Call,
                Kind::Fold => ActionKind::Fold,
                Kind::Bet => ActionKind::Bet,
                Kind::Raise { .. } => {
                    raises += 1;
                    if raises > 8 {
                        return Err(Reason::RaiseLimit);
                    }
                    ActionKind::Raise
                }
                Kind::SmallBlind | Kind::BigBlind | Kind::Return => continue,
            };
            let total = &mut paid[usize::from(action.seat == ip.seat)];
            *total += action.amount;
            if *total >= stack {
                return Err(Reason::EffectiveAllIn);
            }
            let observed = Observed {
                seat: action.seat,
                kind,
                to_call_bb: bb(action.to_call.expect("reconciled voluntary action")),
                amount_bb: bb(action.amount),
                to_bb: bb(*total),
            };
            if action.seat == seat {
                self.decisions.push(Decision {
                    street: frame.street,
                    board: frame.board.clone(),
                    pot_start_bb: bb(frame.pot_start),
                    stack_start_bb: bb(stack),
                    oop: identity(oop),
                    ip: identity(ip),
                    hero: if seat == oop.seat {
                        Position::Oop
                    } else {
                        Position::Ip
                    },
                    hero_cards: cards.clone(),
                    line: line.clone(),
                    pot_before_bb: bb(action.pot_before),
                    observed: observed.clone(),
                });
            }
            line.push(observed);
        }
        Ok(())
    }
}
