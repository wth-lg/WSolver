use super::spots::{Spot, round};
use chop_solver::cards::{Card, parse_board};
use wsolver::{
    equity::omaha::{Combo, parse_range},
    pot_limit::{Game, Round, Street},
};

pub(super) const STREETS: [Street; 3] = [Street::Flop, Street::Turn, Street::River];

pub(super) struct Draft {
    pub board: String,
    pub pot: String,
    pub stacks: [String; 2],
    pub hands: [String; 2],
    pub sizes: [[String; 3]; 3],
    pub rounds: String,
    pub target: String,
    pub threads: String,
}

impl From<&Spot> for Draft {
    fn from(spot: &Spot) -> Self {
        let g = &spot.game;
        Self {
            board: spot.board.clone(),
            pot: g.pot.to_string(),
            stacks: g.stacks.map(|x| x.to_string()),
            hands: spot.hands.clone(),
            sizes: [&g.flop, &g.turn, &g.river].map(|r| {
                [&r.open[0], &r.open[1], &r.raise[0]]
                    .map(|m| m.percent.first().copied().unwrap_or(0).to_string())
            }),
            rounds: spot.rounds.to_string(),
            target: spot.target.to_string(),
            threads: spot.threads.to_string(),
        }
    }
}

fn range(text: &str, seat: &str) -> Result<Vec<Combo>, String> {
    let n = text.split(',').count();
    if !text.is_ascii() || text.len() > 128 || n > 2 || text.trim().is_empty() {
        return Err(format!(
            "{seat} needs one or two four-card hands, up to 128 bytes total."
        ));
    }
    if text
        .split(',')
        .any(|h| h.split_once(':').is_some_and(|(_, w)| w.trim().len() > 8))
    {
        return Err(format!(
            "Use up to 8 characters per {seat} weight, like 0.25."
        ));
    }
    let list = parse_range(text).map_err(|_| {
        format!("{seat} needs four distinct cards per hand and a weight above 0 through 1.")
    })?;
    if list.len() != n {
        return Err(format!(
            "{seat} has the same hand twice. Enter it once with its weight."
        ));
    }
    Ok(list)
}

fn chips(value: &str) -> Result<u32, String> {
    value
        .trim()
        .parse()
        .ok()
        .filter(|n| (1..=9999).contains(n))
        .ok_or_else(|| "Use 1 to 9999 whole chips for the pot and each stack.".into())
}

impl Draft {
    pub fn board(&self) -> Result<Vec<Card>, String> {
        if self.board.len() <= 64
            && self.board.is_ascii()
            && let Ok(cards) = parse_board(&self.board)
            && (3..=5).contains(&cards.len())
        {
            return Ok(cards);
        }
        Err("Use 3, 4 or 5 distinct board cards, like KcTd7h4s.".into())
    }

    pub fn spot(&self) -> Result<Spot, String> {
        let board = self.board()?;
        let start = board.len() - 3;
        let oop = range(&self.hands[0], "OOP")?;
        let ip = range(&self.hands[1], "IP")?;
        let mut blocked: Vec<_> = oop.iter().chain(&ip).map(|c| c.cards).collect();
        let mut pairs = 0;
        for a in &oop {
            for b in &ip {
                if a.cards.iter().chain(&b.cards).all(|c| !board.contains(c))
                    && !a.cards.iter().any(|c| b.cards.contains(c))
                {
                    pairs += 1;
                    blocked.retain(|c| *c != a.cards && *c != b.cards);
                }
            }
        }
        if pairs == 0 {
            return Err(
                "No legal pair. Check for cards shared with the board or the other seat.".into(),
            );
        }
        let pot = chips(&self.pot)?;
        let stacks = [chips(&self.stacks[0])?, chips(&self.stacks[1])?];
        let mut sizes = Vec::new();
        let mut streets = [Round::default(), Round::default(), Round::default()];
        for i in start..3 {
            let street = STREETS[i];
            let mut values = [0; 3];
            for (value, text) in values.iter_mut().zip(&self.sizes[i]) {
                *value = text
                    .trim()
                    .parse()
                    .ok()
                    .filter(|x| *x <= 100)
                    .ok_or_else(|| format!("Use 0 to 100 whole percent on the {street:?}."))?;
            }
            let [a, b, r] = values;
            if a == 0 && b == 0 && r > 0 {
                return Err(format!(
                    "Add an opening bet on the {street:?} or set its raise to 0."
                ));
            }
            streets[i] = round(a, b, r);
            sizes.push(format!("{street:?}   {a}% / {b}%   ·   raise {r}%"));
        }
        let [flop, turn, river] = streets;
        let rounds = self
            .rounds
            .trim()
            .parse()
            .ok()
            .filter(|r| (1..=100_000).contains(r))
            .ok_or("Use 1 to 100,000 whole rounds.")?;
        let threads = self
            .threads
            .trim()
            .parse()
            .ok()
            .filter(|r| (1..=2).contains(r))
            .ok_or("Choose 1 or 2 workers.")?;
        let target = self
            .target
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| (0.0001..=100.).contains(v) && v.to_string().len() <= 8)
            .ok_or("Use a gap goal from 0.0001 to 100 percent of the pot, up to 8 characters.")?;
        let total = oop.len() * ip.len();
        Ok(Spot {
            game: Game {
                start: STREETS[start],
                pot,
                stacks,
                min_bet: 1,
                flop,
                turn,
                river,
            },
            board: self.board.clone(),
            hands: self.hands.clone(),
            rounds,
            target,
            threads,
            custom: true,
            blocked,
            title: "Custom game",
            lesson: format!("{pairs} of {total} pairs fit after card removal."),
            sizes: sizes.join("\n"),
        })
    }
}
