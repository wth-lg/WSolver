//! Guided three-seat study. The flop and turn are fixed. Only the river forks.
mod view;

use super::{
    Screen,
    play::{describe, percent},
};
use crate::desktop::paint::*;
use chop_solver::{
    cards::{Card, card_name, parse_board},
    equity::combo_cards,
};
use eframe::egui::{Rect, Ui, vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::table::{
    Action, Game, Menu,
    deals::streets::{Key, Scenario, Street, exact},
    streets::{Node, Postflop, Tree},
    train::{
        Options, Stop,
        streets::{Plan, Report},
    },
};

const STACKS: [u32; 3] = [10, 16, 22];
const BOARDS: [(&str, f32); 5] = [
    ("2c3d4h7s8s", 1.),
    ("2c3d4h7sKd", 2.),
    ("2c3d4h7sKc", 1.),
    ("2c3d4h7s9d", 2.),
    ("2c3d4h7sQh", 1.),
];

pub(super) struct Explorer {
    tree: Tree,
    deals: Vec<Scenario>,
    rivers: Vec<(Card, f32)>,
    report: Report,
    // Offsets into both the flat key list and the report, in plan row order.
    first: Vec<usize>,
    keys: Vec<Key>,
    line: Vec<Frame>,
    guide: bool,
    status: String,
}

struct Frame {
    node: usize,
    river: Option<Card>,
    mass: Vec<f64>,
    last: String,
    page: Page,
}

enum Page {
    Decision {
        hands: Vec<Holding>,
        selected: usize,
    },
    Draw(Vec<Draw>),
    Finish {
        net: Option<[f64; 3]>,
    },
}

struct Holding {
    combo: u16,
    name: String,
    cards: [Card; 2],
    reach: String,
    choices: Vec<Choice>,
}

struct Choice {
    action: Action,
    child: usize,
    name: String,
    probability: f64,
    frequency: String,
    value: String,
}

struct Draw {
    card: Card,
    name: String,
    weight: f32,
    frequency: String,
}

fn name(node: Node, seat: usize, action: Action) -> String {
    let price = *node.bets().iter().max().unwrap();
    let bet = node.bets()[seat];
    let stack = STACKS[seat] - node.committed()[seat] + bet;
    if let Action::RaiseTo(n) = action
        && price == 0
    {
        let suffix = if n == stack { " all-in" } else { "" };
        return format!("Bet {n}{suffix}");
    }
    describe(action, bet, stack, price)
}

impl Explorer {
    pub(super) fn solve(cancel: &AtomicBool) -> Result<Self, String> {
        let game = Game {
            stacks: STACKS.to_vec(),
            button: 0,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: vec![Menu {
                to: vec![4],
                all_in: false,
            }],
            allow_limps: true,
        };
        let bet = vec![Menu {
            to: vec![2],
            all_in: false,
        }];
        let post = Postflop {
            flop: bet.clone(),
            turn: bet.clone(),
            river: bet,
        };
        let tree = Tree::new(&game, &post, 5000)?;
        let options = Options {
            threads: 3,
            max_iterations: 256,
            target_ticks: Some(0.001),
            max_memory_mb: 32,
        };
        let deals = exact(
            &["AcAh", "KcKs,QdQs:0.5", "9s9c"],
            &BOARDS,
            options.threads,
            cancel,
        )?
        .ok_or("Stopped")?;
        let plan = Plan::new(&tree, &deals, options.threads, 32, cancel)?.ok_or("Stopped")?;
        let report = plan.solve(options, cancel)?.ok_or("Stopped")?;
        let mut first = Vec::with_capacity(tree.node_count() + 1);
        let mut keys = Vec::with_capacity(plan.stats().rows);
        for n in 0..tree.node_count() {
            if cancel.load(Ordering::Relaxed) {
                return Err("Stopped".into());
            }
            first.push(keys.len());
            if let Some(rows) = plan.rows(n) {
                keys.extend(rows.map(|row| row.key));
            }
        }
        first.push(keys.len());
        let mut rivers = Vec::new();
        for (board, weight) in BOARDS {
            rivers.push((parse_board(board)?[4], weight));
        }
        let stop = match report.stopped {
            Stop::Target => "Target met",
            Stop::Iterations => "Round limit",
            Stop::Terminal => "Forced finish",
        };
        let status = format!(
            "{stop}  ·  {} rounds  ·  Mean gain {:.4} chips",
            report.iterations, report.mean_gain
        );
        let mass = deals.iter().map(|s| s.probability).collect();
        let mut study = Self {
            tree,
            deals,
            rivers,
            report,
            first,
            keys,
            line: Vec::new(),
            guide: false,
            status,
        };
        study.push(0, None, mass, "Blinds posted".into());
        Ok(study)
    }

    // Cache only the current path's presentation. Frames preserve hand selection on Back.
    fn push(&mut self, id: usize, river: Option<Card>, mass: Vec<f64>, last: String) {
        let node = self.tree.node(id).unwrap();
        let total = mass.iter().sum::<f64>();
        let page = if node.board_len() == 5 && river.is_none() {
            let draws = self
                .rivers
                .iter()
                .map(|&(card, weight)| {
                    let p = self
                        .deals
                        .iter()
                        .zip(&mass)
                        .filter(|(s, _)| s.board(Street::River)[4] == card)
                        .map(|(_, p)| p)
                        .sum::<f64>();
                    let frequency = if total > 0. {
                        percent(p / total, false)
                    } else {
                        "—".into()
                    };
                    Draw {
                        card,
                        name: card_name(card).to_string(),
                        weight,
                        frequency,
                    }
                })
                .collect();
            Page::Draw(draws)
        } else if let Some(actor) = node.actor() {
            let hands = (self.first[id]..self.first[id + 1])
                .filter(|&i| self.keys[i].board().get(4).copied() == river)
                .map(|i| {
                    let hand = self.report.row(i).unwrap();
                    let combo = self.keys[i].combo;
                    let cards = combo_cards(combo as usize);
                    let [a, b] = cards.map(card_name);
                    let reach = if hand.action_ev.is_none() {
                        "No opponent reach · EV unavailable".into()
                    } else if hand.reach() == 0. {
                        "Off path · Conditional EV only".into()
                    } else {
                        format!("Hand + line   {}", percent(hand.reach(), false))
                    };
                    let choices = node
                        .choices()
                        .enumerate()
                        .map(|(j, (action, child))| {
                            let probability = hand.strategy[j];
                            Choice {
                                action,
                                child: child.index(),
                                name: name(node, actor, action),
                                probability,
                                frequency: percent(probability, false),
                                value: hand
                                    .action_ev
                                    .map_or_else(|| "—".into(), |ev| format!("{:+.3}", ev[j])),
                            }
                        })
                        .collect();
                    Holding {
                        combo,
                        name: format!("{a}{b}"),
                        cards,
                        reach,
                        choices,
                    }
                })
                .collect();
            Page::Decision { hands, selected: 0 }
        } else {
            let net = (total > 0.).then(|| {
                let mut net = [0.; 3];
                for (s, &p) in self.deals.iter().zip(&mass) {
                    if p == 0. {
                        continue;
                    }
                    let outcome = node.settle(s.ranks()).unwrap();
                    for (v, delta) in net.iter_mut().zip(outcome.net) {
                        *v += p / total * delta as f64;
                    }
                }
                net
            });
            Page::Finish { net }
        };
        self.line.push(Frame {
            node: id,
            river,
            mass,
            last,
            page,
        });
    }

    // Carry joint chance and every public action. The inspected hand only
    // chooses a display row. It never filters a later actor's range or a draw.
    fn advance(&mut self, which: usize) {
        let f = self.line.last().unwrap();
        let mut mass = f.mass.clone();
        match &f.page {
            Page::Decision { hands, .. } => {
                let actor = self.tree.node(f.node).unwrap().actor().unwrap();
                for (s, p) in self.deals.iter().zip(&mut mass) {
                    if *p > 0. {
                        let h = hands.iter().find(|h| h.combo == s.combos()[actor]).unwrap();
                        *p *= h.choices[which].probability;
                    }
                }
                let c = &hands[0].choices[which];
                self.push(
                    c.child,
                    f.river,
                    mass,
                    format!(
                        "Step {}   ·   Seat {}   ·   {}",
                        self.line.len(),
                        actor + 1,
                        c.name
                    ),
                );
            }
            Page::Draw(draws) => {
                let d = &draws[which];
                for (s, p) in self.deals.iter().zip(&mut mass) {
                    if s.board(Street::River)[4] != d.card {
                        *p = 0.;
                    }
                }
                self.push(
                    f.node,
                    Some(d.card),
                    mass,
                    format!(
                        "Step {}   ·   River dealt   ·   {}",
                        self.line.len(),
                        d.name
                    ),
                );
            }
            Page::Finish { .. } => {}
        }
    }
}

impl Screen<Explorer> {
    pub(super) fn streets(&mut self, ui: &Ui, row: Rect, area: Rect, gap: f32) -> bool {
        if matches!(self, Self::First) {
            *self = Self::launch(Explorer::solve);
        }
        if self.running(
            ui,
            row,
            area,
            "Solving all streets…",
            "Training three seats from the blinds through the river",
        ) {
            return false;
        }
        if button(ui, row.with_max_x(row.left() + 145.), "Preflop table", None) {
            return true;
        }
        heading(
            ui,
            row.left_center() + vec2(168., 0.),
            "All streets",
            19.,
            TEXT,
        );
        label(
            ui,
            row.left_center() + vec2(290., 0.),
            "Three seats   ·   Blinds 1 / 2   ·   Five weighted rivers",
            15.,
            MUTED,
        );
        match self {
            Self::Ready(study) => study.show(ui, row, area, gap),
            Self::Error(error) => {
                panel(ui, area);
                let inner = area.shrink(24.);
                heading(ui, inner.min + vec2(0., 14.), "Study stopped", 20., TEXT);
                paragraph(
                    ui,
                    inner.with_min_y(inner.top() + 48.),
                    if error.starts_with("Stopped.") {
                        "Start again when you’re ready."
                    } else {
                        error.as_str()
                    },
                    MUTED,
                );
                if button(
                    ui,
                    rect(inner.left(), inner.top() + 120., 150., 36.),
                    "Try again",
                    Some(MINT),
                ) {
                    *self = Self::launch(Explorer::solve);
                    ui.ctx().request_discard("Retry street study");
                }
            }
            _ => {}
        }
        false
    }
}
