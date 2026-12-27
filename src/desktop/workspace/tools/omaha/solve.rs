use chop_solver::cards::{Card, card_name, parse_board};
use std::time::{Duration, Instant};
use wsolver::equity::omaha::{
    self, Combo, Selection,
    river::{self, Action, Node, Options, Row, Solution, Spot},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Example {
    Bluff,
    Capped,
}

#[derive(Clone)]
pub(super) struct Draft {
    pub example: Option<Example>,
    pub board: String,
    pub ranges: [String; 2],
    pub pot: String,
    pub stack: String,
    pub bets: String,
    pub ip_only: bool,
    pub threads: String,
    pub rounds: String,
    pub target: String,
}

impl Default for Draft {
    fn default() -> Self {
        Self::example(Example::Bluff)
    }
}

impl Draft {
    // Match examples/plo_river.rs, including the tighter target.
    pub fn example(example: Example) -> Self {
        let (ranges, stack, bets) = match example {
            Example::Bluff => (["QhQdJh3s", "KhKs9h8d,QcJs9s8c"], "150", "100"),
            Example::Capped => (
                [
                    "QhQdJh3s:0.5,KdKh5c5d:0.4,Jc9c8h6d,KcKs4h9d",
                    "KhKs9h8d:0.7,QcJs9s8c,AcAd6d6s:0.3",
                ],
                "60",
                "33,75,100",
            ),
        };
        Self {
            example: Some(example),
            board: "KcTd7h4s2c".into(),
            ranges: ranges.map(String::from),
            pot: "100".into(),
            stack: stack.into(),
            bets: bets.into(),
            ip_only: example == Example::Bluff,
            threads: Options::default().threads.to_string(),
            rounds: "50000".into(),
            target: "0.001".into(),
        }
    }

    pub fn solve(self) -> Result<Game, String> {
        let options = Options {
            threads: self
                .threads
                .trim()
                .parse()
                .map_err(|_| "Choose 1 to 64 threads.")?,
            max_iterations: self
                .rounds
                .trim()
                .parse()
                .map_err(|_| "Choose 1 to 100,000 rounds.")?,
            target_pct: number(&self.target, "target gap")?,
        };
        let pot = number(&self.pot, "starting pot")?;
        let stack = number(&self.stack, "effective stack")?;
        let mut bets = Vec::new();
        for size in self.bets.split(',') {
            let pct = number(size, "bet size")?;
            if bets.len() == 3 || pct <= 0. || pct > 100. || bets.contains(&pct) {
                return Err("Enter one to three different percentages over 0 and up to 100, such as 33,75,100.".into());
            }
            bets.push(pct);
        }
        let fractions: Vec<_> = bets.iter().map(|n| n / 100.).collect();
        let spot = Spot {
            board: &self.board,
            ranges: self.ranges.each_ref().map(String::as_str),
            pot,
            stack,
            bet_fractions: &fractions,
            ip_only: self.ip_only,
        };
        let start = Instant::now();
        let mut result = river::solve(spot, options)?;
        let elapsed = start.elapsed();
        let board = parse_board(&self.board)?;
        let mut blocked = Vec::new();
        let mut hands = [Vec::new(), Vec::new()];
        for (list, range) in hands.iter_mut().zip(spot.ranges) {
            for combo in omaha::parse_range(range)? {
                let name = combo.cards.map(card_name).concat();
                if combo.cards.iter().any(|c| board.contains(c)) {
                    blocked.push(name);
                } else {
                    list.push(Hand {
                        combo,
                        name,
                        best: omaha::best_five(&board, combo.cards)?,
                    });
                }
            }
        }
        let overlaps = hands[0].len() * hands[1].len() - result.matchups;
        // A missing row has no compatible opponents here. Keep the hand
        // visible and look up reports by card identity, never by row offset.
        for node in &mut result.nodes {
            node.combos.sort_unstable_by_key(|row| row.hand.cards);
        }
        let capped: Vec<_> = bets
            .iter()
            .filter(|&&pct| pot * (pct / 100.) >= stack)
            .map(|pct| format!("{}%", amount(*pct)))
            .collect();
        let cap = match capped.as_slice() {
            [] => None,
            [size] => Some(format!("{size} caps at {} chips", amount(stack))),
            _ => Some(format!(
                "{} merge at {} chips",
                capped.join(", "),
                amount(stack)
            )),
        };
        Ok(Game {
            board,
            pot,
            example: self.example,
            hands,
            blocked,
            overlaps,
            cap,
            result,
            elapsed,
        })
    }
}

fn number(text: &str, name: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("Enter a number for {name}."))
}

pub(super) fn amount(x: f64) -> String {
    let s = x.to_string();
    if s.len() <= 10 {
        s
    } else if x.abs() < 0.0001 || x.abs() >= 1e6 {
        format!("{x:.3e}")
    } else {
        format!("{x:.5}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}

pub(super) struct Game {
    pub result: Solution,
    pub board: Vec<Card>,
    pub pot: f64,
    pub hands: [Vec<Hand>; 2],
    pub example: Option<Example>,
    pub cap: Option<String>,
    pub blocked: Vec<String>,
    pub overlaps: usize,
    pub elapsed: Duration,
}

pub(super) struct Hand {
    pub combo: Combo,
    pub name: String,
    pub best: Selection,
}

impl Hand {
    pub fn at<'a>(&self, node: &'a Node) -> Option<&'a Row> {
        let i = node
            .combos
            .binary_search_by_key(&self.combo.cards, |r| r.hand.cards)
            .ok()?;
        let row = &node.combos[i];
        (row.reach > 0. && row.ev.iter().all(|v| v.is_finite())).then_some(row)
    }
}

impl Game {
    // Avoid identical button labels for bets that differ past display precision.
    pub fn price(&self, n: f64) -> String {
        let text = amount(n);
        if self.result.nodes.iter().any(|node|matches!(node.line.last(),Some(Action::Bet(other)) if *other!=n && amount(*other)==text)) {
            if (0.0001..1e9).contains(&n) {n.to_string()} else {format!("{n:e}")}
        } else {text}
    }

    pub fn decision(&self, line: &[Action]) -> Option<usize> {
        self.result.nodes.iter().position(|n| n.line == line)
    }
}
