//! Observations at the time of each choice. A decision contains neither
//! showdown data nor a range or strategy for either player.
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

impl Decision {
    // Two different cent amounts can collapse to the same f32 bet size.
    pub(super) fn fits_solver_precision(&self) -> bool {
        let exact =
            |bb: f64| (bb - f64::from(bb as f32)).abs() * (self.big_blind_cents as f64) < 0.5;
        [self.pot_start_bb, self.stack_start_bb, self.pot_before_bb]
            .into_iter()
            .all(exact)
            && self
                .line
                .iter()
                .chain([&self.observed])
                .all(|step| exact(step.to_bb) && exact(step.amount_bb) && exact(step.to_call_bb))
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

    /// Given the nodes for study_lines(), return the observed action's index in
    /// the final node only when every actor, kind and street total matches at
    /// solver precision. The caller supplies the board, stacks, ranges and menus.
    /// A node echoes the requested line even if the solver chose a nearby size.
    pub fn matched_action(&self, nodes: &[NodeReport]) -> Option<usize> {
        let lines = self.study_lines()?;
        if nodes.len() != lines.len() || !self.fits_solver_precision() {
            return None;
        }
        let mut matched = None;
        for ((node, path), step) in nodes
            .iter()
            .zip(lines)
            .zip(self.line.iter().chain([&self.observed]))
        {
            let player = if step.seat == self.oop.seat { 0 } else { 1 };
            if node.line != path || node.player != player {
                return None;
            }
            let mut exact = node
                .actions
                .iter()
                .enumerate()
                .filter(|(_, a)| a.kind == step.kind && a.amount == step.to_bb as f32);
            matched = Some(exact.next()?.0);
            if exact.next().is_some() {
                return None;
            }
        }
        matched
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
