//! Selected-board study. The flop and turn are fixed. Only the river forks.
mod setup;
mod view;

use super::{
    Screen,
    play::{describe, percent},
};
use crate::desktop::paint::*;
use chop_solver::{
    cards::{Card, card_name},
    equity::combo_cards,
};
use eframe::egui::{Rect, Ui, vec2};
use setup::Draft;
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::table::{
    Action,
    deals::streets::{Key, Scenario, Street},
    streets::{Node, Tree},
    train::{
        Options, PrizeOptions, Stop,
        streets::{Plan, PrizeReport, Report},
    },
};

enum Profile {
    Chips(Report),
    Prizes(PrizeReport),
}

impl Profile {
    fn report(&self) -> &Report {
        match self {
            Self::Chips(r) => r,
            Self::Prizes(r) => &r.changes,
        }
    }
}

struct Explorer {
    stacks: Vec<u32>,
    draft: Draft,
    example: bool,
    tree: Tree,
    deals: Vec<Scenario>,
    rivers: Vec<(Card, f32)>,
    profile: Profile,
    // Offsets into both the flat key list and the report, in plan row order.
    first: Vec<usize>,
    keys: Vec<Key>,
    line: Vec<Frame>,
    guide: bool,
    status: String,
}

struct Frame {
    via: usize,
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
        net: Option<Vec<Outcome>>,
    },
}

#[derive(Clone, Default)]
struct Outcome {
    final_chips: f64,
    net_chips: f64,
    prize_ev: f64,
    net_prize: f64,
}

// Keep small nonzero gains and changes distinguishable from zero.
fn amount(value: f64, digits: usize, signed: bool) -> String {
    let sign = if signed && value > 0. { "+" } else { "" };
    if value == 0. {
        format!("{:.digits$}", 0.)
    } else if value.abs() < 0.5 * 10f64.powi(-(digits as i32)) {
        format!("{sign}{value:.1e}")
    } else {
        format!("{sign}{value:.digits$}")
    }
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

fn name(start: u32, node: Node, seat: usize, action: Action) -> String {
    let price = *node.bets().iter().max().unwrap();
    let bet = node.bets()[seat];
    let stack = start - node.committed()[seat] + bet;
    if let Action::RaiseTo(n) = action
        && price == 0
    {
        let suffix = if n == stack { " all-in" } else { "" };
        return format!("Bet {n}{suffix}");
    }
    describe(action, bet, stack, price)
}

impl Explorer {
    fn train(
        draft: Draft,
        stacks: Vec<u32>,
        tree: Tree,
        deals: Vec<Scenario>,
        rivers: Vec<(Card, f32)>,
        options: Options,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let ladder = draft.prizes.then(|| draft.ladder()).transpose()?;
        let plan = Plan::new(
            &tree,
            &deals,
            options.threads,
            options.max_memory_mb,
            cancel,
        )?
        .ok_or("Stopped")?;
        let profile = if let Some(ladder) = ladder {
            let settings = PrizeOptions {
                threads: options.threads,
                max_memory_mb: options.max_memory_mb,
                max_iterations: options.max_iterations,
                target_prize: Some(setup::TARGET),
            };
            Profile::Prizes(
                plan.solve_prizes(&ladder, settings, cancel)?
                    .ok_or("Stopped")?,
            )
        } else {
            Profile::Chips(plan.solve(options, cancel)?.ok_or("Stopped")?)
        };
        let report = profile.report();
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
        let stop = match report.stopped {
            Stop::Target => "Target met",
            Stop::Iterations => "Round limit",
            Stop::Terminal => "Forced finish",
        };
        let status = format!(
            "{stop} · {} {} · Mean gain {} {}",
            report.iterations,
            if report.iterations == 1 {
                "round"
            } else {
                "rounds"
            },
            amount(report.mean_gain, 5, false),
            draft.unit()
        );
        let mass = deals.iter().map(|s| s.probability).collect();
        let mut study = Self {
            stacks,
            example: draft.same_game(&Draft::default()),
            draft,
            tree,
            deals,
            rivers,
            profile,
            first,
            keys,
            line: Vec::new(),
            guide: false,
            status,
        };
        study.push(0, None, mass, "Blinds posted".into(), 0);
        Ok(study)
    }

    // Cache only the current path's presentation. Frames preserve hand selection on Back.
    fn push(&mut self, id: usize, river: Option<Card>, mass: Vec<f64>, last: String, via: usize) {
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
                    let hand = self.profile.report().row(i).unwrap();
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
                                name: name(self.stacks[actor], node, actor, action),
                                probability,
                                frequency: percent(probability, false),
                                value: hand
                                    .action_ev
                                    .map_or_else(|| "—".into(), |ev| amount(ev[j], 3, true)),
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
                let mut net = vec![Outcome::default(); self.stacks.len()];
                for (world, (s, &p)) in self.deals.iter().zip(&mass).enumerate() {
                    if p == 0. {
                        continue;
                    }
                    let outcome = node.settle(s.ranks()).unwrap();
                    let weight = p / total;
                    // Price each compatible settlement before averaging. A
                    // surviving stack can be worth different prizes on each deal.
                    let prizes = match &self.profile {
                        Profile::Prizes(report) => {
                            Some((&report.baseline, report.net(id, world).unwrap()))
                        }
                        Profile::Chips(_) => None,
                    };
                    for (i, row) in net.iter_mut().enumerate() {
                        let delta = outcome.net[i] as f64;
                        row.net_chips += weight * delta;
                        row.final_chips += weight * (self.stacks[i] as f64 + delta);
                        if let Some((before, changes)) = prizes {
                            row.net_prize += weight * changes[i];
                            row.prize_ev += weight * (before[i] + changes[i]);
                        }
                    }
                }
                net
            });
            Page::Finish { net }
        };
        self.line.push(Frame {
            via,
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
                    which,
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
                    which,
                );
            }
            Page::Finish { .. } => {}
        }
    }
}

#[derive(Default)]
pub(super) struct Panel {
    screen: Screen<Explorer>,
    draft: Draft,
    // Keep the last playable line intact until its replacement succeeds.
    saved: Option<Box<Explorer>>,
}

impl Panel {
    pub(super) fn stop(&self) {
        self.screen.stop();
    }

    fn start(&mut self) {
        let draft = self.draft.clone();
        self.screen = Screen::launch(move |cancel| draft.solve(cancel));
    }

    pub(super) fn streets(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) -> bool {
        if matches!(self.screen, Screen::First) {
            self.start();
        }
        if self.screen.running(
            ui,
            row,
            area,
            "Solving all streets…",
            "Training on selected boards from the blinds through the river",
        ) {
            return false;
        }
        let Screen::Ready(study) = &mut self.screen else {
            return self.edit(ui, row, area, gap);
        };
        // The same game has identical action, river and hand order. Replay
        // the public choices with fresh reaches from the new strategy.
        if let Some(old) = self.saved.take()
            && old.draft.same_game(&study.draft)
        {
            for (i, frame) in old.line.iter().enumerate() {
                if i > 0 {
                    study.advance(frame.via);
                }
                if let (
                    Page::Decision { selected, .. },
                    Page::Decision {
                        selected: previous, ..
                    },
                ) = (&mut study.line[i].page, &frame.page)
                {
                    *selected = *previous;
                }
            }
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
        let prizes = study.draft.prizes;
        let objective = if prizes { "Prize ICM" } else { "Chips" };
        label(
            ui,
            row.left_center() + vec2(290., 0.),
            format_args!(
                "{objective}   ·   {} seats   ·   Rivers  {}",
                study.stacks.len(),
                study.rivers.len()
            ),
            15.,
            BLUE,
        );
        let switch = button(
            ui,
            rect(row.right() - 412., row.top(), 136., 34.),
            if prizes { "Try chips" } else { "Try Prize ICM" },
            None,
        );
        if button(
            ui,
            rect(row.right() - 266., row.top(), 120., 34.),
            "Edit game",
            Some(MINT),
        ) || switch
        {
            self.draft = study.draft.clone();
            if switch {
                self.draft.prizes = !prizes;
            }
            if let Screen::Ready(old) = std::mem::replace(&mut self.screen, Screen::Edited) {
                self.saved = Some(old);
            }
            ui.ctx().request_discard("Edit all streets");
        } else {
            study.show(ui, row, area, gap);
        }
        false
    }
}
