//! Private replay inputs. Only the current, unlocked Study supplies actions and hands.
mod file;
mod page;
pub(super) use page::Page;

use super::*;
use chop_solver::spot::Menu;
use serde::{Deserialize, Serialize};

const INVALID: &str = "This rule set is damaged or incomplete.";
const STALE: &str = "The path, actions or live hands changed. Return to the original solve.";
const LIMIT: &str = "Save one or two decisions for the same seat. Use a different line for each.";

fn board_text(board: &[Card]) -> String {
    board
        .iter()
        .copied()
        .map(card_name)
        .collect::<Vec<_>>()
        .join(" ")
}

// Compare the exact input text (including blocked combos) and all legal action
// amounts. A different percentage can map to the very same all-in.
fn game(study: &Study) -> Result<String, String> {
    let tree = study.solved.tree();
    let s = tree.spot();
    if study.board.len() != 5
        || !s.locks.is_empty()
        || !s.after.is_empty()
        || s.flop.is_some()
        || s.turn.is_some()
        || s.turn_ip.is_some()
        || s.flop_ip.is_some()
    {
        return Err("Start with an unlocked river Study.".into());
    }
    if s.board.len() + s.oop_range.len() + s.ip_range.len() > file::MAX {
        return Err("Shorten the range inputs to fit a saved rule set.".into());
    }
    let sizes = |m: &Menu| {
        let Menu {
            bet,
            bet_chips,
            raise,
            donk,
            raise_chips,
            raise_x,
            bet_geometric,
            allin,
        } = m;
        serde_json::json!([
            bet,
            bet_chips,
            raise,
            donk,
            raise_chips,
            raise_x,
            bet_geometric,
            allin
        ])
    };
    let decisions = tree
        .decisions()
        .iter()
        .map(|d| {
            let actions = d
                .choices
                .iter()
                .map(|a| (&a.key, a.action.amount.to_bits()))
                .collect::<Vec<_>>();
            (&d.line, d.player, actions)
        })
        .collect::<Vec<_>>();
    serde_json::to_string(&(
        &s.board,
        s.pot.to_bits(),
        s.stack.to_bits(),
        &s.oop_range,
        &s.ip_range,
        sizes(&s.river),
        s.river_ip.as_ref().map(sizes),
        s.allin_threshold.to_bits(),
        s.raise_cap,
        decisions,
    ))
    .map_err(|_| INVALID.into())
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Pin {
    line: Vec<String>,
    actor: usize,
    scope: Scope,
    // Cards and exact conditional share in the original study.
    hands: Vec<(String, u64)>,
    // Ordered native keys and hundredths of a percent.
    actions: Vec<(String, u32)>,
}

impl Pin {
    fn capture(study: &Study, rule: &Rule) -> Result<Self, String> {
        let solved = &study.solved;
        let deals = solved.distribution(rule.node)?.ok_or(STALE)?;
        let d = deals.decision;
        let hands = rule
            .rows
            .iter()
            .map(|&i| {
                let h = &deals.hands[d.player][i];
                (
                    h.combo.cards.map(card_name).concat(),
                    h.probability.to_bits(),
                )
            })
            .collect();
        let actions = d
            .choices
            .iter()
            .map(|a| (a.key.clone(), rule.mix[a.column]))
            .collect();
        Ok(Self {
            line: d.line.clone(),
            actor: d.player,
            scope: rule.scope,
            hands,
            actions,
        })
    }

    fn resolve(&self, study: &Study, earlier: &[Rule]) -> Result<Rule, String> {
        let d = study
            .solved
            .tree()
            .decision(&self.line)
            .map_err(|_| STALE)?;
        if d.player != self.actor || self.actions.len() != d.choices.len() {
            return Err(STALE.into());
        }
        // At least the original draft hand must be selectable. Rebuild the
        // scope from the live distribution, including rows without EVs.
        let hand = study.decisions[d.index]
            .hands
            .iter()
            .find(|h| {
                let name = cards(h);
                self.hands.iter().any(|(s, _)| *s == name)
            })
            .ok_or(STALE)?;
        let mix = self.actions.iter().map(|(_, p)| *p).collect();
        let rule = Rule::for_hand(study, d.index, hand, self.scope, mix, earlier)?;
        if Self::capture(study, &rule)? != *self {
            return Err(STALE.into());
        }
        Ok(rule)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    board: [Card; 5],
    game: String,
    pins: Vec<Pin>,
}

impl Recipe {
    fn capture(study: &Study, rules: &[Rule]) -> Result<Self, String> {
        let game = game(study)?;
        if !(1..=2).contains(&rules.len()) {
            return Err(LIMIT.into());
        }
        let pins = rules
            .iter()
            .map(|r| Pin::capture(study, r))
            .collect::<Result<_, _>>()?;
        let board = study.board.as_slice().try_into().map_err(|_| INVALID)?;
        let recipe = Self { board, game, pins };
        recipe.check_lines()?;
        Ok(recipe)
    }

    fn check_lines(&self) -> Result<(), String> {
        if self.pins.iter().any(|p| {
            p.hands.len() > 1326 || p.actions.len() > crate::desktop::model::menus::MAX_ACTIONS
        }) {
            return Err(INVALID.into());
        }
        match self.pins.as_slice() {
            [_] => Ok(()),
            [a, b] if a.actor == b.actor && a.line != b.line => {
                let (first, later) = if a.line.len() < b.line.len() {
                    (a, b)
                } else {
                    (b, a)
                };
                if let Some([next, ..]) = later.line.strip_prefix(first.line.as_slice())
                    && first.actions.iter().any(|(key, w)| key == next && *w == 0)
                    && first
                        .hands
                        .iter()
                        .any(|(h, _)| later.hands.iter().any(|(k, _)| k == h))
                {
                    return Err(
                        "One rule prevents a hand from reaching the other. Change its mix.".into(),
                    );
                }
                Ok(())
            }
            _ => Err(LIMIT.into()),
        }
    }

    fn resolve(&self, study: &Study) -> Result<Vec<Rule>, String> {
        self.check_lines()?;
        if self
            .board
            .iter()
            .enumerate()
            .any(|(i, c)| *c >= 52 || self.board[..i].contains(c))
        {
            return Err(INVALID.into());
        }
        if self.board.as_slice() != study.board {
            return Err(format!(
                "Return to the saved river {} with the same setup.",
                board_text(&self.board)
            ));
        }
        if self.game != game(study)? {
            return Err("Different river setup. Match the board, pot, stacks, sizes and both ranges exactly.".into());
        }
        let mut pins = Vec::new();
        for pin in &self.pins {
            pins.push(pin.resolve(study, &pins)?);
        }
        Ok(pins)
    }
}
