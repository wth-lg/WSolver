use chop_solver::{
    cards::{Card, parse_board, parse_card, rank, rank_char, suit},
    solve::NodeReport,
    tree::{Action, Kind},
};
use serde_json::json;
use std::thread;
use wsolver::{Spot, Stop, solve_with_estimate};

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub board: String,
    pub pot: String,
    pub stack: String,
    pub oop: String,
    pub ip: String,
    pub bets: String,
    pub threads: String,
    pub target: String,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            board: "Qs 9h 4d 2c 7s".into(),
            pot: "12".into(),
            stack: "36".into(),
            oop: "22+,A2+,K5+,K2s+,Q7+,Q3s+,J8+,J4s+,T8+,T5s+,98,95s+,85s+,75s+,64s+,53s+,43s"
                .into(),
            ip: "44+,A7+,A2s+,K9+,K5s+,Q9+,Q6s+,J9+,J7s+,T8+,97s+,86s+,75s+,65s,54s".into(),
            bets: "50, 100".into(),
            threads: thread::available_parallelism()
                .map_or(2, |n| n.get().min(8))
                .to_string(),
            target: "0.1".into(),
        }
    }
}

impl Setup {
    pub fn cards(&self) -> Result<Vec<Card>, String> {
        let cards = parse_board(&self.board)?;
        if !(3..=5).contains(&cards.len()) {
            return Err("Enter 3, 4 or 5 different cards, like Qs 9h 4d.".into());
        }
        Ok(cards)
    }

    fn spot(&self, count: usize) -> Result<Spot, String> {
        let number = |s: &str, name: &str| {
            s.trim()
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.)
                .ok_or_else(|| format!("Enter a positive number for {name}."))
        };
        let pot = number(&self.pot, "the pot")?;
        let stack = number(&self.stack, "the effective stack")?;
        let target = number(&self.target, "the target gap")?;
        let threads = self
            .threads
            .trim()
            .parse::<usize>()
            .map_err(|_| "Enter a thread count from 1 to 64.")?;
        let mut bets = self
            .bets
            .split(',')
            .map(|s| number(s, "each bet size"))
            .collect::<Result<Vec<_>, _>>()?;
        if bets.len() > 2 || bets.iter().any(|b| *b < 1.) {
            return Err("Enter one or two bet sizes in % of pot, like 50, 100. Minimum 1%.".into());
        }
        bets.sort_by(f32::total_cmp);
        let threshold = 0.95_f32;
        let mut lines = vec![vec![], vec!["check".to_owned()]];
        for pct in &bets {
            // The engine snaps near-stack bets to all-in before matching lines.
            let amount = pct / 100. * pot;
            let amount = if amount >= threshold * stack {
                stack
            } else {
                amount
            };
            lines.push(vec![format!("bet:{amount}")]);
        }
        let current = json!({"bet":bets,"allin":false});
        let later = json!({"bet":[50],"allin":false});
        let mut spec = json!({
            "board": self.board, "pot": pot, "stack": stack, "oop_range": self.oop, "ip_range": self.ip,
            "river": later, "raise_cap": 0, "allin_threshold": threshold, "lines": lines,
            "threads": threads, "target_exploitability": target,
            "max_iterations": 2000, "max_seconds": 15, "max_memory_mb": 1536
        });
        if count == 3 {
            spec["turn"] = later;
        }
        spec[match count {
            3 => "flop",
            4 => "turn",
            _ => "river",
        }] = current;
        serde_json::from_value(spec).map_err(|e| e.to_string())
    }

    pub fn validate(&self) -> Result<(), String> {
        let board = self.cards()?;
        let spot = self.spot(board.len())?;
        spot.validate()?;
        if !(1..=64).contains(&spot.threads) {
            return Err("Choose between 1 and 64 threads.".into());
        }
        let first = chop_solver::range::parse_range(&self.oop, &board)?;
        let second = chop_solver::range::parse_range(&self.ip, &board)?;
        if !first.iter().any(|a| {
            second
                .iter()
                .any(|b| !a.overlaps(b) && a.weight * b.weight > 0.)
        }) {
            return Err(
                "Choose ranges with at least one pair of hands that can be dealt together.".into(),
            );
        }
        Ok(())
    }

    pub fn solve(&self) -> Result<Study, String> {
        let board = self.cards()?;
        let (estimate, result) = solve_with_estimate(self.spot(board.len())?)?;
        // Two requested bets can become the same all-in. Each remaining bet
        // has a matching call, whose amount is the actual price to continue.
        let mut decisions = Vec::new();
        let mut last_call = None;
        for node in result.nodes {
            let title = if node.line.is_empty() {
                "First to act".into()
            } else if node.line[0] == "check" {
                "After check".into()
            } else {
                let call = node
                    .actions
                    .iter()
                    .find(|a| a.kind == Kind::Call)
                    .ok_or("No call offered")?;
                if last_call == Some(call.amount) {
                    continue;
                }
                last_call = Some(call.amount);
                format!("Facing {} bb", chips(call.amount))
            };
            decisions.push(Decision::new(title, node)?);
        }
        Ok(Study {
            board,
            decisions,
            stopped: result.stopped,
            gap: result.exploitability_pct,
            iterations: result.iterations,
            mib: estimate.total_mb,
        })
    }
}

pub fn chips(value: f32) -> String {
    if value > 0. && value < 0.01 {
        return value.to_string();
    }
    format!("{value:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

pub struct Study {
    pub board: Vec<Card>,
    pub decisions: Vec<Decision>,
    pub stopped: Stop,
    pub gap: f64,
    pub iterations: u32,
    pub mib: f64,
}

pub struct Decision {
    pub title: String,
    pub position: &'static str,
    pub actions: Vec<Action>,
    pub hands: Vec<Hand>,
    pub cells: Vec<Cell>,
    pub mix: Vec<f32>,
}

pub struct Hand {
    pub cards: [Card; 2],
    pub frequency: Vec<f32>,
    pub ev: Vec<f32>,
    pub weight: f32,
}

impl Hand {
    pub fn best_ev(&self) -> f32 {
        self.ev.iter().copied().fold(f32::NEG_INFINITY, f32::max)
    }

    pub fn loss(&self, action: usize) -> f32 {
        self.best_ev() - self.ev[action]
    }

    pub fn cell(&self) -> usize {
        class_index(self.cards)
    }
}

pub fn class_index([a, b]: [Card; 2]) -> usize {
    let (x, y) = (12 - rank(a), 12 - rank(b));
    let (high, low) = (x.min(y), x.max(y));
    let (r, c) = if suit(a) == suit(b) {
        (high, low)
    } else {
        (low, high)
    };
    r as usize * 13 + c as usize
}

pub struct Cell {
    pub indices: Vec<usize>,
    pub mix: Vec<f32>,
}

pub fn class(i: usize) -> String {
    let (r, c) = ((i / 13) as u8, (i % 13) as u8);
    let suffix = if r == c {
        ""
    } else if r < c {
        "s"
    } else {
        "o"
    };
    format!(
        "{}{}{suffix}",
        rank_char(12 - r.min(c)),
        rank_char(12 - r.max(c))
    )
}

impl Decision {
    fn new(title: String, node: NodeReport) -> Result<Self, String> {
        let mut hands = Vec::new();
        let mut cells: Vec<_> = (0..169)
            .map(|_| Cell {
                indices: vec![],
                mix: vec![0.; node.actions.len()],
            })
            .collect();
        let mut mix = vec![0.; node.actions.len()];
        for combo in node.combos {
            let Some(ev) = combo.ev.into_iter().collect::<Option<Vec<_>>>() else {
                continue;
            };
            if combo.reach <= 0. || ev.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let hand = Hand {
                cards: [
                    parse_card(&combo.cards[..2])?,
                    parse_card(&combo.cards[2..])?,
                ],
                frequency: combo.strategy,
                ev,
                weight: combo.reach,
            };
            let cell = &mut cells[hand.cell()];
            cell.indices.push(hands.len());
            for (i, f) in hand.frequency.iter().enumerate() {
                cell.mix[i] += hand.weight * f;
                mix[i] += hand.weight * f;
            }
            hands.push(hand);
        }
        for values in cells.iter_mut().map(|c| &mut c.mix).chain([&mut mix]) {
            let total = values.iter().sum::<f32>();
            if total > 0. {
                for v in values {
                    *v /= total;
                }
            }
        }
        Ok(Self {
            title,
            position: if node.player == 0 {
                "Out of position"
            } else {
                "In position"
            },
            actions: node.actions,
            hands,
            cells,
            mix,
        })
    }

    pub fn example(&self) -> usize {
        self.hands
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let peak = |h: &Hand| h.frequency.iter().copied().fold(0., f32::max);
                peak(a).total_cmp(&peak(b))
            })
            .map_or(0, |(i, _)| i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_stack_practice_shows_one_price_and_grades_only_dealable_hands() {
        let input = Setup {
            pot: "10".into(),
            stack: "5".into(),
            oop: "KhKs,3d3s,AhAs".into(),
            ip: "AhQh,AhQd".into(),
            ..Setup::default()
        };
        let study = input.solve().unwrap();
        assert_eq!(study.decisions.len(), 3);
        assert_eq!(study.decisions[2].title, "Facing 5 bb");
        let root = &study.decisions[0];
        assert_eq!(root.hands.len(), 2);
        assert!(root.cells[0].indices.is_empty());
        let kings = root.hands.iter().find(|h| class(h.cell()) == "KK").unwrap();
        assert_eq!(kings.loss(1), 0.);
        assert!(kings.loss(0) > 0.);

        let near_shove = Setup {
            stack: "10".into(),
            bets: "94, 95".into(),
            ..input
        };
        let study = near_shove.solve().unwrap();
        assert_eq!(study.decisions[2].title, "Facing 9.4 bb");
        assert_eq!(study.decisions[3].title, "Facing 10 bb");
    }
}
