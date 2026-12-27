use super::{Profile, Screen};
use chop_solver::{
    cards::{Card, card_name, parse_board, parse_card},
    equity::{COMBOS, combo_cards},
};
use std::sync::atomic::Ordering;
use wsolver::table::{
    deals::streets::{self, Scenario, Street},
    sampled::Posterior,
};

// Both passes are bounded before enumeration. Keep only the conditioned buffer.
const LIMIT: u128 = 500_000;

#[derive(Clone)]
pub(super) struct Selection {
    pub flop: String,
    pub turn: String,
    pub rivers: String,
    pub all: bool,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            flop: "3c4d5h".into(),
            turn: "8s".into(),
            rivers: "Kc,9d:2".into(),
            all: false,
        }
    }
}

pub(super) struct Comparison {
    pub board: Vec<Card>,
    pub post: Posterior,
    pub hands: Vec<Vec<Row>>,
    pub cards: Vec<Row>,
}

pub(super) struct Row {
    pub cards: Vec<Card>,
    pub name: String,
    pub chance: [f64; 2],
    pub multiple: [bool; 2],
}

type WeightedBoards = Vec<(String, f32)>;

impl Selection {
    fn boards(&self) -> Result<(Vec<Card>, WeightedBoards), String> {
        let mut board = parse_board(self.flop.trim())
            .map_err(|_| "Enter three different flop cards like 3c4d5h.")?;
        if board.len() != 3 {
            return Err("Enter three flop cards like 3c4d5h.".into());
        }
        let flop = board.iter().copied().map(card_name).collect::<String>();
        if self.all {
            return Ok((board, vec![(flop, 1.)]));
        }
        let turn = parse_card(self.turn.trim()).map_err(|_| "Enter one turn card like 8s.")?;
        if board.contains(&turn) {
            return Err("Choose a turn card outside the flop.".into());
        }
        board.push(turn);
        let mut boards = Vec::new();
        for token in self.rivers.split(',') {
            if boards.len() == 6 {
                return Err(
                    "Use up to six rivers, or choose All turns for every legal runout.".into(),
                );
            }
            let (river, weight) = token.split_once(':').unwrap_or((token, "1"));
            let river = parse_card(river.trim()).map_err(|_| "List river cards like Kc,9d:2.")?;
            if board.contains(&river) {
                return Err("Choose rivers outside the flop and turn.".into());
            }
            let weight = weight
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|w| w.is_finite() && *w > 0.)
                .ok_or("Each river needs a positive weight like 9d:2.")?;
            boards.push((
                format!("{flop}{}{}", card_name(turn), card_name(river)),
                weight,
            ));
        }
        Ok((board, boards))
    }

    pub fn compare(&self, profile: &Profile) -> Screen<Comparison> {
        if self.flop.len() > 256
            || (!self.all && (self.turn.len() > 256 || self.rivers.len() > 256))
        {
            return Screen::Error("Use up to 256 bytes per board field.".into());
        }
        let selection = if self.all {
            Self {
                flop: self.flop.clone(),
                all: true,
                ..Self::default()
            }
        } else {
            self.clone()
        };
        let (tree, report, line) = (
            profile.tree.clone(),
            profile.report.clone(),
            profile.line.clone(),
        );
        Screen::launch(move |stop| {
            let (board, input) = selection.boards()?;
            let boards: Vec<_> = input.iter().map(|(s, w)| (s.as_str(), *w)).collect();
            let ranges: Vec<_> = report.ranges.iter().map(String::as_str).collect();
            let estimate = streets::estimate(&ranges, &boards)?;
            if estimate.candidates > LIMIT {
                let tip = if estimate.private_deals > LIMIT {
                    "Go back and train fewer hands per seat, or try Blocker demo."
                } else {
                    "Choose Pick rivers with fewer cards, or try Blocker demo."
                };
                return Err(format!(
                    "{} candidates exceed 500,000. {tip}",
                    estimate.candidates
                ));
            }
            let live = tree.replay(&line)?.live_mask();
            let mut hands = vec![vec![[0.; 2]; COMBOS]; ranges.len()];
            let mut cards = [[0.; 2]; 52];
            let mut add = |deals: &[Scenario], column: usize| -> Result<(), String> {
                for deal in deals {
                    if stop.load(Ordering::Relaxed) {
                        return Err("Stopped".into());
                    }
                    let next = deal.board(Street::River)[board.len()];
                    cards[next as usize][column] += deal.probability;
                    for (seat, &combo) in deal.combos().iter().enumerate() {
                        if live & (1 << seat) != 0 {
                            hands[seat][combo as usize][column] += deal.probability;
                        }
                    }
                }
                Ok(())
            };
            // Compare with the same blocked, weighted prior, including folded seats.
            add(
                &streets::exact(&ranges, &boards, 4, stop)?.ok_or("Stopped")?,
                0,
            )?;
            let post = report
                .condition(&tree, &line, &boards, 4, stop)
                .map_err(|error| {
                    if error.starts_with("No training support") {
                        "A possible hand has no training sample on this line. Go back to Edit setup and train more batches or fewer hands.".into()
                    } else {
                        error
                    }
                })?
                .ok_or("Stopped")?;
            add(&post.scenarios, 1)?;
            let mut cards = rows(&cards, |i| vec![i as Card]);
            // Surface changes from blockers ahead of the many unaffected cards.
            let change = |r: &Row| (r.chance[1] - r.chance[0]).abs();
            cards.sort_by(|a, b| change(b).total_cmp(&change(a)));
            Ok(Comparison {
                board,
                post,
                hands: hands
                    .iter()
                    .map(|values| rows(values, |i| combo_cards(i).to_vec()))
                    .collect(),
                cards,
            })
        })
    }
}

fn rows(values: &[[f64; 2]], cards: impl Fn(usize) -> Vec<Card>) -> Vec<Row> {
    // Rounding to 1.0 need not mean certainty when another outcome has tiny mass.
    let multiple = [0, 1].map(|c| values.iter().filter(|v| v[c] > 0.).nth(1).is_some());
    let mut rows = Vec::new();
    for (i, &chance) in values.iter().enumerate() {
        if chance[0] > 0. {
            let cards = cards(i);
            let name = cards.iter().copied().map(card_name).collect();
            rows.push(Row {
                cards,
                name,
                chance,
                multiple,
            });
        }
    }
    rows.sort_by(|a, b| b.chance[1].total_cmp(&a.chance[1]));
    rows
}
