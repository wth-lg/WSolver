use chop_solver::cards::{Card, card_name};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use wsolver::equity::omaha::{
    self, Combo, Selection,
    river::{self, Action, Control, Node, Options, Progress, Row, Schedule, Solution, Spot},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Example {
    Bluff,
    Capped,
    Full,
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
    pub schedule: Option<Schedule>,
    pub seconds: Option<u64>,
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
            Example::Full => (["*", "*"], "100", "33,50,100"),
            Example::Capped => (
                [
                    "QhQdJh3s:0.5,KdKh5c5d:0.4,Jc9c8h6d,KcKs4h9d",
                    "KhKs9h8d:0.7,QcJs9s8c,AcAd6d6s:0.3",
                ],
                "60",
                "33,75,100",
            ),
        };
        let full = example == Example::Full;
        Self {
            example: Some(example),
            schedule: full.then_some(Schedule::DcfrPlus),
            seconds: None,
            board: if full { "2c7d9hJsQs" } else { "KcTd7h4s2c" }.into(),
            ranges: ranges.map(String::from),
            pot: "100".into(),
            stack: stack.into(),
            bets: bets.into(),
            ip_only: example == Example::Bluff,
            threads: if full { 8 } else { Options::default().threads }.to_string(),
            rounds: if full { "256" } else { "50000" }.into(),
            target: if full { "0.01" } else { "0.001" }.into(),
        }
    }

    pub fn request(&self) -> Result<Request<'_>, String> {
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
        if !(1..=64).contains(&options.threads) {
            return Err("Choose 1 to 64 threads.".into());
        }
        if !(1..=100_000).contains(&options.max_iterations) {
            return Err("Choose 1 to 100,000 rounds.".into());
        }
        if !(0.0..=100.).contains(&options.target_pct) {
            return Err("Choose a target gap between 0 and 100% of the pot.".into());
        }
        Ok(Request {
            draft: self,
            options,
            pot,
            stack,
            bets,
            fractions,
        })
    }

    pub fn solve(
        self,
        cancel: &AtomicBool,
        record: impl FnMut(Progress) + Send,
    ) -> Result<Game, String> {
        let request = self.request()?;
        let Request {
            pot,
            stack,
            options,
            ref bets,
            ..
        } = request;
        let spot = request.spot();
        let start = Instant::now();
        let control = Control {
            schedule: self.schedule,
            cancel: Some(cancel),
            time_limit: self.seconds.map(Duration::from_secs),
        };
        let mut result =
            river::solve_controlled(spot, options, control, record)?.ok_or("Solve cancelled.")?;
        let elapsed = start.elapsed();
        let board = result.board.to_vec();
        let blocked = result
            .blocked
            .iter()
            .map(|h| h.cards.map(card_name).concat())
            .collect();
        let mut hands = [Vec::new(), Vec::new()];
        for (list, range) in hands.iter_mut().zip(&result.hands) {
            list.reserve(range.len());
            for &combo in range {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Solve cancelled.".into());
                }
                list.push(Hand {
                    combo,
                    name: combo.cards.map(card_name).concat(),
                    best: omaha::best_five(&board, combo.cards)?,
                });
            }
        }
        let overlaps = hands[0].len() * hands[1].len() - result.matchups;
        // A missing row has no compatible opponents here. Keep the hand
        // visible and look up reports by card identity, never by row offset.
        for node in &mut result.nodes {
            if cancel.load(Ordering::Relaxed) {
                return Err("Solve cancelled.".into());
            }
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

pub(super) struct Request<'a> {
    draft: &'a Draft,
    pub options: Options,
    pot: f64,
    stack: f64,
    bets: Vec<f64>,
    fractions: Vec<f64>,
}

impl Request<'_> {
    pub fn spot(&self) -> Spot<'_> {
        Spot {
            board: &self.draft.board,
            ranges: self.draft.ranges.each_ref().map(String::as_str),
            pot: self.pot,
            stack: self.stack,
            bet_fractions: &self.fractions,
            ip_only: self.draft.ip_only,
        }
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
