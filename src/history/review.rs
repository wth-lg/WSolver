//! Observations at the time of each choice. A decision contains neither
//! showdown data nor a range or strategy for either player.
pub(crate) mod fees;
pub mod flop;
pub(crate) mod preflop;

use super::{Frame, Hand, Kind, Player, Street};
use chop_solver::{solve::NodeReport, tree::Kind as ActionKind};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    NoPostflop,
    NoDealtHero,
    HeroFolded,
    MultiwayAtStreetStart,
    MissingPrice,
    EffectiveAllIn,
    RaiseLimit,
}

#[derive(Clone, Debug, Serialize)]
pub struct Decision {
    pub street: Street,
    pub board: Vec<String>,
    pub big_blind_cents: i64,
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

#[derive(Clone, Debug, Serialize)]
pub struct Seat {
    pub seat: u8,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Oop,
    Ip,
}

#[derive(Clone, Debug, Serialize)]
pub struct Observed {
    pub seat: u8,
    pub kind: ActionKind,
    /// Actual stack exhaustion. A covering bet at the effective limit can
    /// model as AllIn without exhausting the bettor, and a call stays Call.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub all_in: bool,
    pub to_call_bb: f64,
    /// New chips paid by this action.
    pub amount_bb: f64,
    /// Total paid by this seat on this street, as used by solver actions.
    pub to_bb: f64,
}

/// Only the public line before the choice and the acting player's cards.
pub struct Prefix {
    pub street: Street,
    pub board: Vec<String>,
    pub big_blind_cents: i64,
    pub pot_start_bb: f64,
    pub stack_start_bb: f64,
    pub seats: [u8; 2],
    pub hero: Position,
    pub hero_cards: [String; 2],
    pub line: Vec<Observed>,
    pub pot_before_bb: f64,
}

impl Decision {
    pub fn prefix(&self) -> Prefix {
        Prefix {
            street: self.street,
            board: self.board.clone(),
            big_blind_cents: self.big_blind_cents,
            pot_start_bb: self.pot_start_bb,
            stack_start_bb: self.stack_start_bb,
            seats: [self.oop.seat, self.ip.seat],
            hero: self.hero,
            hero_cards: self.hero_cards.clone(),
            line: self.line.clone(),
            pot_before_bb: self.pot_before_bb,
        }
    }

    pub(super) fn fits_solver_precision(&self) -> bool {
        self.prefix().fits_solver_precision() && self.observed.fits(self.big_blind_cents)
    }

    pub fn study_lines(&self) -> Option<Vec<Vec<String>>> {
        self.prefix().study_lines()
    }

    /// Match the recorded choice only after verifying all preceding actions.
    pub fn matched_action(&self, nodes: &[NodeReport]) -> Option<usize> {
        let prefix = self.prefix();
        let node = prefix.decision_node(nodes)?;
        if !self.observed.fits(self.big_blind_cents) || self.observed.seat != prefix.hero_seat() {
            return None;
        }
        self.observed.column(node)
    }
}

impl Observed {
    pub fn fits(&self, blind: i64) -> bool {
        [self.to_bb, self.amount_bb, self.to_call_bb]
            .into_iter()
            .all(|bb| exact(bb, blind))
    }

    fn column(&self, node: &NodeReport) -> Option<usize> {
        let mut exact = node
            .actions
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == self.kind && a.amount == self.to_bb as f32);
        let column = exact.next()?.0;
        exact.next().is_none().then_some(column)
    }
}

// Stored prices must reproduce the replay's original whole-cent division.
fn exact(bb: f64, blind: i64) -> bool {
    let cents = (bb * blind as f64).round() as i64;
    cents as f64 / blind as f64 == bb && model_bb(cents, blind).is_ok()
}

fn model_bb(cents: i64, blind: i64) -> Result<f32, &'static str> {
    // The ledger fits exactly in f64. Subtract the original cents before
    // rounding the product so even a half-cent tie fails in either direction.
    let bb = (cents as f64 / blind as f64) as f32;
    let error = f64::from(bb).mul_add(blind as f64, -(cents as f64));
    ((0..1 << 53).contains(&cents) && (1..1 << 53).contains(&blind) && error.abs() < 0.5)
        .then_some(bb)
        .ok_or("Study cannot preserve these amounts to the cent.")
}

impl Prefix {
    pub fn hero_seat(&self) -> u8 {
        self.seats[usize::from(self.hero == Position::Ip)]
    }

    pub fn to_call(&self) -> f64 {
        let paid = |ours| {
            self.line
                .iter()
                .rev()
                .find(|a| (a.seat == self.hero_seat()) == ours)
                .map_or(0., |a| a.to_bb)
        };
        paid(false) - paid(true)
    }

    pub(super) fn check_prices(&self) -> bool {
        // The difference of two checked totals can have f64 subtraction noise.
        let blind = self.big_blind_cents;
        self.fits_solver_precision()
            && model_bb((self.to_call() * blind as f64).round() as i64, blind).is_ok()
    }

    fn fits_solver_precision(&self) -> bool {
        [self.pot_start_bb, self.stack_start_bb, self.pot_before_bb]
            .into_iter()
            .all(|bb| exact(bb, self.big_blind_cents))
            && self.line.iter().all(|step| step.fits(self.big_blind_cents))
    }

    /// Request every prefix in Spot::lines so the caller can verify actual menu sizes.
    pub fn study_lines(&self) -> Option<Vec<Vec<String>>> {
        let mut lines = vec![Vec::new()];
        for step in &self.line {
            let mut path = lines.last()?.clone();
            path.push(match step.kind {
                ActionKind::Check => "check".into(),
                ActionKind::Bet => format!("bet:{}", step.to_bb),
                ActionKind::Raise => format!("raise:{}", step.to_bb),
                ActionKind::AllIn => "allin".into(),
                _ => return None,
            });
            lines.push(path);
        }
        Some(lines)
    }

    /// The native report echoes requested tokens even for nearby sizes.
    /// Verify the actual menu and seat at each step, including the final actor.
    pub(super) fn decision_node<'a>(&self, nodes: &'a [NodeReport]) -> Option<&'a NodeReport> {
        let lines = self.study_lines()?;
        if nodes.len() != lines.len() || !self.fits_solver_precision() {
            return None;
        }
        for (i, (node, path)) in nodes.iter().zip(lines).enumerate() {
            let seat = *self.seats.get(node.player)?;
            if node.line != path {
                return None;
            }
            if let Some(step) = self.line.get(i) {
                if step.seat != seat {
                    return None;
                }
                step.column(node)?;
            } else if seat != self.hero_seat() {
                return None;
            }
        }
        nodes.last()
    }
}

fn street_order(hand: &Hand) -> Vec<(&Player, i64)> {
    let mut seats: Vec<_> = hand.players.iter().map(|p| (p, p.stack)).collect();
    seats.sort_by_key(|(p, _)| (p.seat <= hand.button, p.seat));
    seats
}

impl Frame {
    fn paid(&self, seat: u8) -> i64 {
        self.actions
            .iter()
            .filter(|a| a.seat == seat)
            .map(|a| a.amount)
            .sum()
    }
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
        let mut live = street_order(hand);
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
                *stack -= frame.paid(p.seat);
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
                    // The heads-up solver caps raises per street.
                    if raises > 8 {
                        return Err(Reason::RaiseLimit);
                    }
                    ActionKind::Raise
                }
                Kind::SmallBlind | Kind::BigBlind | Kind::Return => continue,
            };
            let total = &mut paid[usize::from(action.seat == ip.seat)];
            *total += action.amount;
            if *total >= stack && hand.players.len() != 2 {
                return Err(Reason::EffectiveAllIn);
            }
            // Keep an oversized wager at its recorded amount for replay.
            // Only an exact effective shove can be the native all-in action.
            let kind = if *total == stack && matches!(kind, ActionKind::Bet | ActionKind::Raise) {
                ActionKind::AllIn
            } else {
                kind
            };
            let observed = Observed {
                seat: action.seat,
                kind,
                all_in: action.all_in,
                to_call_bb: bb(action.to_call.ok_or(Reason::MissingPrice)?),
                amount_bb: bb(action.amount),
                to_bb: bb(*total),
            };
            if action.seat == seat {
                self.decisions.push(Decision {
                    street: frame.street,
                    board: frame.board.clone(),
                    big_blind_cents: hand.big_blind,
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

#[cfg(test)]
mod tests {
    use crate::history::replay;
    use serde_json::json;

    #[test]
    fn both_sides_of_a_half_cent_are_ambiguous() {
        let fits = |cents| {
            let bb = f64::from(cents) / 1000.;
            super::Observed {
                seat: 1,
                kind: super::ActionKind::Bet,
                all_in: false,
                to_call_bb: 0.,
                amount_bb: bb,
                to_bb: bb,
            }
            .fits(1000)
        };
        // Both middle prices become 16,384,062.5 cents in the solver.
        assert!(fits(16_384_061));
        assert!(!fits(16_384_062));
        assert!(!fits(16_384_063));
        assert!(fits(16_384_064));
    }

    #[test]
    fn a_fold_facing_nine_does_not_match_a_fold_facing_eight() {
        let records = replay(include_str!("../../examples/replay.txt"));
        let review = records[2].review.as_ref().unwrap();
        let fold = review.decisions.last().unwrap();
        assert_eq!(fold.observed.to_call_bb, 9.);
        for bet in [8, 9] {
            let spot = serde_json::from_value(json!({
                "board": fold.board.join(" "), "pot": fold.pot_start_bb, "stack": fold.stack_start_bb,
                "oop_range": "8h8d", "ip_range": "6s6c",
                "river": {"bet": [], "bet_chips": [bet], "allin": false},
                "target_exploitability": 0.01, "max_iterations": 2,
                "lines": fold.study_lines().unwrap(),
            })).unwrap();
            let nodes = wsolver::solve(spot).unwrap().nodes;
            assert_eq!(fold.matched_action(&nodes), (bet == 9).then_some(0));
        }
    }
}
