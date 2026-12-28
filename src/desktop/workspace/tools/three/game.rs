use crate::desktop::model::{class, class_index};
use chop_solver::{
    cards::{Card, card_name, parse_board},
    range::parse_range,
    solve::ComboReport,
    three::{Node, build},
    tree::Kind,
};
use wsolver::{ThreeSolution, ThreeSpot, from_json};

fn example() -> ThreeSpot {
    from_json(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/examples/three.json"
    )))
    .expect("built-in three-player spot")
}

#[derive(Clone)]
pub(super) struct Draft {
    pub board: String,
    pub pot: String,
    pub ranges: [String; 3],
    pub stacks: [String; 3],
    pub turn: String,
    pub river: String,
    pub target: String,
    pub rounds: String,
    pub seconds: String,
    pub threads: String,
}

impl Default for Draft {
    fn default() -> Self {
        let s = example();
        let size = s.river.bet[0].to_string();
        Self {
            board: s.board,
            pot: s.pot.to_string(),
            ranges: s.ranges,
            stacks: s.stacks.map(|n| n.to_string()),
            turn: size.clone(),
            river: size,
            target: s.target_exploitability.to_string(),
            rounds: s.max_iterations.to_string(),
            seconds: "15".into(),
            threads: s.threads.to_string(),
        }
    }
}

pub(super) struct Game {
    pub board: Vec<Card>,
    pub pot: f32,
    pub stacks: [f32; 3],
    pub hands: [Vec<Hand>; 3],
    pub paths: Vec<Path>,
    pub solution: ThreeSolution,
}

pub(super) struct Hand {
    pub cards: [Card; 2],
    pub class: String,
    pub keys: [String; 3],
}

pub(super) fn available(h: &ComboReport) -> bool {
    h.reach > 0. && h.ev.iter().all(|v| v.is_some_and(f32::is_finite))
}

pub(super) struct Path {
    // Each pair identifies the previous decision and its action column.
    pub history: Vec<(usize, usize)>,
    pub next: Vec<Next>,
}

#[derive(Clone, Copy)]
pub(super) enum Next {
    Seat(usize),
    River,
    Showdown,
    Won,
}

// Keep line indices in the same order as the solver's reports. The public
// tree supplies exact chip amounts, including any stack-limited all-in.
fn visit(
    node: &Node,
    line: &mut Vec<String>,
    lines: &mut Vec<Vec<String>>,
    paths: &mut Vec<Path>,
    history: &mut Vec<(usize, usize)>,
) -> Result<Next, String> {
    let (actions, children) = match node {
        Node::Decision {
            actions, children, ..
        } => (actions, children),
        Node::River(_) => return Ok(Next::River),
        Node::End { folded, .. } => {
            return Ok(if folded.iter().filter(|&&f| f).count() == 2 {
                Next::Won
            } else {
                Next::Showdown
            });
        }
    };
    if lines.len() == 64 {
        return Err("Use fewer bet sizes to stay within 64 decisions.".into());
    }
    let index = lines.len();
    lines.push(line.clone());
    paths.push(Path {
        history: history.clone(),
        next: Vec::new(),
    });
    for (k, (action, child)) in actions.iter().zip(children).enumerate() {
        let key = match action.kind {
            Kind::Check => "check".into(),
            Kind::Fold => "fold".into(),
            Kind::Call => "call".into(),
            Kind::Bet => format!("bet:{}", action.amount),
            Kind::AllIn => "allin".into(),
            Kind::Raise => return Err("Raises are unavailable in this tool.".into()),
        };
        line.push(key);
        history.push((index, k));
        let next = visit(child, line, lines, paths, history)?;
        paths[index].next.push(next);
        history.pop();
        line.pop();
    }
    Ok(Next::Seat(index))
}

fn number(text: &str, name: &str) -> Result<f32, String> {
    text.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("Enter a number for {name}."))
}

// The native three-player tree drops chip amounts at or below this
// threshold and merges sizes closer than this. The smallest pot on either
// street is the starting pot. Stack caps can still turn both bets into a shove.
const CHIP_EPS: f32 = 0.001;

fn bets(text: &str, street: &str, pot: f32) -> Result<Vec<f32>, String> {
    let mut sizes = Vec::<f32>::new();
    for item in text.split(',') {
        let pct = number(item, street)?;
        if pct < 1. || sizes.len() == 2 || sizes.contains(&pct) {
            return Err(format!(
                "Enter one or two different {street} of at least 1% each."
            ));
        }
        let amount = pct / 100. * pot;
        if !amount.is_finite()
            || amount <= CHIP_EPS
            || sizes
                .iter()
                .any(|&size| (size / 100. * pot - amount).abs() < CHIP_EPS)
        {
            return Err(format!(
                "Choose {street} over {CHIP_EPS} bb and at least {CHIP_EPS} bb apart at the starting pot."
            ));
        }
        sizes.push(pct);
    }
    Ok(sizes)
}

impl Draft {
    pub fn setup(&self) -> Result<(ThreeSpot, Vec<Card>), String> {
        let mut spot = example();
        spot.lines.clear();
        spot.board = self.board.clone();
        let board = parse_board(&spot.board)?;
        if !matches!(board.len(), 4 | 5) {
            return Err("Enter four turn cards or five river cards.".into());
        }
        spot.ranges = self.ranges.clone();
        for i in 0..3 {
            spot.stacks[i] = number(&self.stacks[i], &format!("Seat {} stack", i + 1))?;
            if spot.stacks[i] > 0. && spot.stacks[i] <= CHIP_EPS {
                return Err(format!(
                    "Use zero for an all-in seat or a stack over {CHIP_EPS} bb for Seat {}.",
                    i + 1
                ));
            }
        }
        spot.pot = number(&self.pot, "starting pot")?;
        if spot.pot <= 0. {
            return Err("Enter a positive starting pot in bb.".into());
        }
        spot.river.bet = bets(&self.river, "river bets", spot.pot)?;
        if board.len() == 4 {
            let mut turn = spot.river.clone();
            turn.bet = bets(&self.turn, "turn bets", spot.pot)?;
            spot.turn = Some(turn);
        }
        spot.raise_cap = 0;
        spot.max_memory_mb = Some(128);
        Ok((spot, board))
    }

    pub fn solve(self) -> Result<Game, String> {
        let (mut spot, board) = self.setup()?;
        let mut hands = [Vec::new(), Vec::new(), Vec::new()];
        for (i, rows) in hands.iter_mut().enumerate() {
            let combos = parse_range(&spot.ranges[i], &board).map_err(|e| {
                let error = if e.len() > 180 {
                    "Use comma-separated hands such as KK,AKs:0.5."
                } else {
                    &e
                };
                format!("Seat {} range — {error}", i + 1)
            })?;
            if combos.is_empty() {
                return Err(format!(
                    "Give Seat {} a positive-weight hand that doesn’t share a board card.",
                    i + 1
                ));
            }
            for hand in combos {
                let [a, b] = hand.cards.map(card_name);
                let class = class(class_index(hand.cards));
                let keys = [format!("{a}{b}"), format!("{b}{a}"), class.clone()]
                    .map(|s| s.to_ascii_lowercase());
                rows.push(Hand {
                    cards: hand.cards,
                    class,
                    keys,
                });
            }
        }
        spot.target_exploitability = number(&self.target, "target gain")?;
        if spot.target_exploitability < 0. {
            return Err("Choose a nonnegative mean gain target.".into());
        }
        spot.max_iterations = self
            .rounds
            .trim()
            .parse()
            .ok()
            .filter(|n| (1..=100_000).contains(n))
            .ok_or("Choose 1 to 100,000 rounds.")?;
        spot.threads = self
            .threads
            .trim()
            .parse()
            .ok()
            .filter(|n| (1..=8).contains(n))
            .ok_or("Choose 1 to 8 threads.")?;
        spot.max_seconds = Some(
            self.seconds
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=30).contains(n))
                .ok_or("Choose 1 to 30 whole seconds.")?
                .into(),
        );
        let (root, _) = build(&spot)?;
        let mut paths = Vec::new();
        visit(
            &root,
            &mut Vec::new(),
            &mut spot.lines,
            &mut paths,
            &mut Vec::new(),
        )?;
        let pot = spot.pot;
        let stacks = spot.stacks;
        let solution = wsolver::three(spot)?;
        Ok(Game {
            board,
            pot,
            stacks,
            hands,
            paths,
            solution,
        })
    }
}
