//! Finite street studies. Draw only the cards needed at the next decision.
mod field;
mod flops;
mod practice;
mod rare;
mod satellite;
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
use setup::{Draft, Mode};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::table::{
    Action,
    deals::streets::{Key, Scenario, Street},
    streets::{Node, Tree},
    train::{
        Options, PrizeOptions, Stop, TournamentField,
        streets::{Plan, PrizeReport, Report},
    },
};

enum Profile {
    Chips(Report),
    Prizes(Box<PrizeReport>, TournamentField),
}

impl Profile {
    fn report(&self) -> &Report {
        match self {
            Self::Chips(r) => r,
            Self::Prizes(r, _) => &r.changes,
        }
    }
}

enum Start {
    Blinds(Box<Draft>),
    Turn {
        button: usize,
        blinds: [u32; 2],
        ante: u32,
        bets: [u32; 2],
    },
}

enum Boards {
    Rivers(Vec<(Card, String)>),
    Selected(Vec<flops::Prefix>),
}

impl Boards {
    fn matches(&self, draw: usize, board: &[Card]) -> bool {
        match self {
            Self::Rivers(rivers) => board[4] == rivers[draw].0,
            Self::Selected(prefixes) => board.starts_with(&prefixes[draw].key),
        }
    }
}

pub(super) struct Explorer {
    stacks: Vec<u32>,
    start: Start,
    hint: Option<&'static str>,
    tree: Tree,
    deals: Vec<Scenario>,
    boards: Boards,
    summary: String,
    profile: Profile,
    // Offsets into both the flat key list and the report, in plan row order.
    first: Vec<usize>,
    keys: Vec<Key>,
    line: Vec<Frame>,
    trial: Option<practice::Trial>,
    lesson: bool,
    guide: bool,
    status: String,
}

// The two entrances share the trained game. Only the line, guide and drill
// belong to a visit from the chart.
#[derive(Default)]
pub(in super::super) struct ChartVisit {
    challenge: Option<rare::Visit>,
    line: Vec<Frame>,
    trial: Option<practice::Trial>,
    guide: bool,
}

impl ChartVisit {
    pub(in super::super) fn practicing(&self) -> bool {
        self.trial.is_some() || self.challenge.is_some()
    }

    fn exchange(&mut self, study: &mut Explorer) {
        std::mem::swap(&mut self.line, &mut study.line);
        std::mem::swap(&mut self.trial, &mut study.trial);
        std::mem::swap(&mut self.guide, &mut study.guide);
    }

    fn show(&mut self, study: &mut Explorer, ui: &mut Ui, row: Rect, area: Rect, gap: f32) {
        self.exchange(study);
        if study.line.is_empty() {
            let root = &self.line[0];
            study.push(0, None, root.mass.clone(), root.last.clone(), 0);
        }
        if study.trial.is_some() {
            study.practice(ui, row, area, gap);
        } else {
            heading(ui, row.left_center(), "Blinds to flop", 19., TEXT);
            let rules = "Table lesson   ·   4 bb each   ·   5 weighted paths";
            label(ui, row.left_center() + vec2(158., 0.), rules, 15., BLUE);
            readout(
                ui,
                row.with_max_x(row.right() - 320.),
                "chart lesson",
                || format!("Blinds to flop. {rules}"),
            );
            study.show(ui, row, area, gap);
        }
        self.exchange(study);
    }
}

struct Frame {
    via: usize,
    node: usize,
    draw: Option<usize>,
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
    Deal(Vec<flops::Chance>),
    Finish {
        net: Option<Vec<Outcome>>,
        uncalled: Option<(usize, u32)>,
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

fn chance(p: f64, total: f64, multiple: bool) -> String {
    if total == 0. {
        "—".into()
    } else if p > 0. && !multiple {
        "100%".into()
    } else if p > 0. && p >= total {
        ">99.99%".into()
    } else if p > 0. && p / total == 0. {
        "<0.01%".into()
    } else {
        percent(p / total, false)
    }
}

struct Holding {
    row: usize,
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
    basis: String,
    available: bool,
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
    fn cash_lesson(&self) -> bool {
        matches!(&self.start, Start::Blinds(d) if d.mode == Mode::Cash)
    }

    fn same_game(&self, draft: &Draft) -> bool {
        matches!(&self.start, Start::Blinds(previous) if previous.same_game(draft))
    }

    pub(super) fn after_preflop(
        game: wsolver::table::Game,
        line: &[(usize, Action)],
        deals: Vec<Scenario>,
        rivers: Vec<(Card, String)>,
        bets: [u32; 2],
        rounds: u32,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        use wsolver::table::{
            Menu,
            streets::{Postflop, Street},
        };
        let options = Options {
            threads: 4,
            max_iterations: rounds,
            max_memory_mb: 32,
            target_ticks: Some(setup::TARGET),
        };
        let opening = |amount| {
            vec![Menu {
                to: vec![amount],
                all_in: false,
            }]
        };
        let post = Postflop {
            flop: vec![],
            turn: opening(bets[0]),
            river: opening(bets[1]),
        };
        let tree = Tree::after_preflop(&game, &post, line, 5000).map_err(|e| {
            if e == "betting tree exceeds node budget" {
                "Over 5,000 nodes. Try fewer active seats."
            } else {
                e
            }
        })?;
        for (street, title) in [(Street::Turn, "Turn"), (Street::River, "River")] {
            if !(0..tree.node_count()).any(|i| {
                let node = tree.node(i).unwrap();
                node.street() == street
                    && node.choices().any(|(a, _)| matches!(a, Action::RaiseTo(_)))
            }) {
                return Err(format!(
                    "{title} bet unavailable. Choose a size that fits a live stack. Only an exact all-in may be below {} chips.",
                    game.big_blind
                ));
            }
        }
        let start = Start::Turn {
            button: game.button,
            blinds: [game.small_blind, game.big_blind],
            ante: game.ante,
            bets,
        };
        Explorer::train(
            start,
            game.stacks,
            tree,
            deals,
            Boards::Rivers(rivers),
            options,
            cancel,
        )
    }

    fn train(
        start: Start,
        stacks: Vec<u32>,
        tree: Tree,
        deals: Vec<Scenario>,
        boards: Boards,
        options: Options,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let (field, hint, unit) = match &start {
            Start::Blinds(draft) => (
                draft
                    .prizes
                    .then(|| draft.field.build(&stacks))
                    .transpose()?,
                draft.hint(),
                draft.unit(),
            ),
            Start::Turn { .. } => (None, None, "chips"),
        };
        let plan = Plan::new(
            &tree,
            &deals,
            options.threads,
            options.max_memory_mb,
            cancel,
        )?
        .ok_or("Stopped")?;
        let grouped = matches!(boards, Boards::Selected(_));
        let settings = PrizeOptions {
            threads: options.threads,
            max_memory_mb: options.max_memory_mb,
            max_iterations: options.max_iterations,
            target_prize: options.target_ticks,
        };
        let (profile, summary) = match &boards {
            Boards::Rivers(rivers) => {
                let profile = if let Some(field) = field {
                    Profile::Prizes(
                        Box::new(
                            plan.solve_field(&field, settings, cancel)?
                                .ok_or("Stopped")?,
                        ),
                        field,
                    )
                } else {
                    Profile::Chips(plan.solve(options, cancel)?.ok_or("Stopped")?)
                };
                (
                    profile,
                    format!("{} seats   ·   Rivers  {}", stacks.len(), rivers.len()),
                )
            }
            Boards::Selected(_) => {
                let (profile, stats) = if let Some(field) = field {
                    let g = plan
                        .solve_field_grouped(&field, settings, cancel)?
                        .ok_or("Stopped")?;
                    (Profile::Prizes(Box::new(g.report), field), g.stats)
                } else {
                    let g = plan.solve_grouped(options, cancel)?.ok_or("Stopped")?;
                    (Profile::Chips(g.report), g.stats)
                };
                let deals = if stats.scenarios == 1 {
                    "deal"
                } else {
                    "deals"
                };
                let groups = if stats.groups == 1 { "group" } else { "groups" };
                (
                    profile,
                    format!("{} {deals} · {} {groups}", stats.scenarios, stats.groups),
                )
            }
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
            unit
        );
        // Scaling every world equally keeps tiny conditional masses representable
        // through later actions. Only ratios of these masses enter the display.
        let (last, scale) = match start {
            Start::Blinds(ref draft) if draft.mode == Mode::Cash => (
                "Blinds 1 / 2   ·   2 chips = 1 bb   ·   No raises",
                2_f64.powi(256),
            ),
            Start::Blinds(ref draft) if draft.mode == Mode::Paths => (
                "Blinds posted   ·   Only selected paths shape play",
                2_f64.powi(256),
            ),
            Start::Blinds(_) if grouped => (
                "Blinds posted   ·   Selected flops shape play from the start",
                2_f64.powi(256),
            ),
            Start::Blinds(_) => ("Blinds posted", 1.),
            Start::Turn { .. } => ("Preflop fixed   ·   Flop checked through", 2_f64.powi(256)),
        };
        let mass = deals.iter().map(|s| s.probability * scale).collect();
        let mut study = Self {
            trial: None,
            lesson: matches!(&start, Start::Blinds(d) if !d.prizes && d.same_game(&Draft::lesson())),
            stacks,
            hint,
            start,
            tree,
            deals,
            boards,
            summary,
            profile,
            first,
            keys,
            line: Vec::new(),
            guide: false,
            status,
        };
        study.push(0, None, mass, last.into(), 0);
        Ok(study)
    }

    // Replay the chosen example through the same public actions as manual play.
    // Back can inspect every preceding decision, including each preflop call.
    fn short_call(&mut self) -> Result<(), String> {
        use Action::{Call, Check, Fold, RaiseTo};
        for action in [
            Call,
            Call,
            Call,
            Call,
            Call,
            Check,
            Check,
            RaiseTo(2),
            Call,
            Fold,
            Call,
            Call,
        ] {
            let node = self.tree.node(self.line.last().unwrap().node).unwrap();
            let column = node
                .choices()
                .position(|(a, _)| a == action)
                .ok_or("The side pot example needs its original betting menu.")?;
            self.advance(column);
        }
        self.begin();
        Ok(())
    }

    // Cache only the current path's presentation. Frames preserve hand selection on Back.
    fn push(&mut self, id: usize, draw: Option<usize>, mass: Vec<f64>, last: String, via: usize) {
        let node = self.tree.node(id).unwrap();
        let total = mass.iter().sum::<f64>();
        // At a contested cash lesson showdown, deal the rest of the
        // chosen path even though there are no later betting decisions.
        let reveal = if node.actor().is_some() {
            node.board_len()
        } else if self.cash_lesson() && node.live_mask().count_ones() > 1 {
            5
        } else {
            0
        };
        let page = if let Boards::Selected(prefixes) = &self.boards
            && draw.map_or(0, |i| prefixes[i].key.len()) < reveal
        {
            Page::Deal(flops::chances(prefixes, draw, &self.deals, &mass))
        } else if let Boards::Rivers(rivers) = &self.boards
            && node.board_len() == 5
            && draw.is_none()
        {
            let mut by_card = [0.; 52];
            for (s, &p) in self.deals.iter().zip(&mass) {
                by_card[s.board(Street::River)[4] as usize] += p;
            }
            let multiple = by_card.iter().filter(|&&p| p > 0.).nth(1).is_some();
            let draws = rivers
                .iter()
                .map(|(card, basis)| {
                    let p = by_card[*card as usize];
                    let frequency = chance(p, total, multiple);
                    Draw {
                        card: *card,
                        name: card_name(*card).to_string(),
                        basis: basis.clone(),
                        available: p > 0. || matches!(self.start, Start::Blinds(_)),
                        frequency,
                    }
                })
                .collect();
            Page::Draw(draws)
        } else if let Some(actor) = node.actor() {
            let hands = (self.first[id]..self.first[id + 1])
                .filter(|&i| draw.is_none_or(|d| self.boards.matches(d, self.keys[i].board())))
                .map(|i| {
                    let hand = self.profile.report().row(i).unwrap();
                    let combo = self.keys[i].combo;
                    let cards = combo_cards(combo as usize);
                    let [a, b] = cards.map(card_name);
                    let reach = if hand.action_ev.is_none() {
                        "No opponent reach · EV unavailable".into()
                    } else if hand.own_reach == 0. {
                        "Off path · Conditional EV only".into()
                    } else {
                        let p = if hand.reach() == 0. {
                            "<0.01%".to_owned()
                        } else {
                            percent(hand.reach(), false)
                        };
                        format!("Hand + line   {p}")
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
                        row: i,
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
            let mut uncalled = None;
            let net = (total > 0.).then(|| {
                let stacks = match &self.profile {
                    Profile::Chips(_) => self.stacks.as_slice(),
                    Profile::Prizes(_, field) => field.stacks(),
                };
                let mut net = vec![Outcome::default(); stacks.len()];
                for (world, (s, &p)) in self.deals.iter().zip(&mass).enumerate() {
                    if p == 0. {
                        continue;
                    }
                    let outcome = node.settle(s.ranks()).unwrap();
                    uncalled = outcome.uncalled;
                    let weight = p / total;
                    // Price each compatible settlement before averaging. A
                    // surviving stack can be worth different prizes on each deal.
                    let prizes = match &self.profile {
                        Profile::Prizes(report, _) => {
                            Some((&report.baseline, report.net(id, world).unwrap()))
                        }
                        Profile::Chips(_) => None,
                    };
                    for (i, row) in net.iter_mut().enumerate() {
                        let delta = if i < self.stacks.len() {
                            outcome.net[i] as f64
                        } else {
                            0.
                        };
                        row.net_chips += weight * delta;
                        row.final_chips += weight * (stacks[i] as f64 + delta);
                        if let Some((before, changes)) = prizes {
                            row.net_prize += weight * changes[i];
                            row.prize_ev += weight * (before[i] + changes[i]);
                        }
                    }
                }
                net
            });
            Page::Finish { net, uncalled }
        };
        self.line.push(Frame {
            via,
            node: id,
            draw,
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
                    f.draw,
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
            Page::Draw(_) | Page::Deal(_) => {
                let (index, title) = match (&self.boards, &f.page) {
                    (Boards::Rivers(rivers), _) => (
                        which,
                        format!("River dealt   ·   {}", card_name(rivers[which].0)),
                    ),
                    (Boards::Selected(prefixes), Page::Deal(choices)) => {
                        let i = choices[which].index;
                        let prefix = &prefixes[i];
                        (
                            i,
                            format!("{} dealt   ·   {}", prefix.street(), prefix.name),
                        )
                    }
                    _ => unreachable!(),
                };
                for (s, p) in self.deals.iter().zip(&mut mass) {
                    if !self.boards.matches(index, s.board(Street::River)) {
                        *p = 0.;
                    }
                }
                self.push(
                    f.node,
                    Some(index),
                    mass,
                    format!("Step {}   ·   {title}", self.line.len()),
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
    edit_field: Option<field::Settings>,
    satellite: Screen<satellite::Lesson>,
    rare: Screen<rare::Lesson>,
    pub(super) challenge: Option<rare::Visit>,
    // Keep the last playable line intact until its replacement succeeds.
    saved: Option<Box<Explorer>>,
}

impl Panel {
    pub(super) fn cash() -> Self {
        Self {
            draft: Draft::cash(),
            ..Self::default()
        }
    }

    pub(super) fn flops() -> Self {
        Self {
            draft: Draft::flops(false),
            ..Self::default()
        }
    }

    pub(super) fn stop(&self) {
        self.screen.stop();
        self.satellite.stop();
        self.rare.stop();
    }

    fn start(&mut self) {
        let draft = self.draft.clone();
        self.screen = Screen::launch(move |cancel| draft.solve(cancel));
    }

    pub(super) fn streets(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        area: Rect,
        gap: f32,
        mut visit: Option<&mut ChartVisit>,
    ) -> bool {
        if !matches!(self.satellite, Screen::First) {
            self.satellite(ui, row, area, gap);
            return false;
        }
        if self.edit_field.is_some() {
            self.tournament(ui, row, area, gap);
            return false;
        }
        if matches!(self.screen, Screen::First) {
            self.start();
        }
        let several = self.draft.mode != Mode::Fixed;
        if self.screen.running(
            ui,
            row,
            area,
            if self.draft.mode == Mode::Cash {
                "Training from blinds to flop…"
            } else if self.draft.mode == Mode::Paths {
                "Solving selected paths…"
            } else if several {
                "Solving several flops…"
            } else {
                "Solving all streets…"
            },
            if self.draft.mode == Mode::Flops {
                "Training from the blinds with all legal turns and rivers"
            } else {
                "Training on selected boards from the blinds through the river"
            },
        ) {
            return false;
        }
        if self.draft.mode == Mode::Cash
            && let Screen::Error(error) = &self.screen
        {
            paragraph(ui, area.shrink(18.), error, CORAL);
            if visit.is_none()
                && button(ui, row.with_max_x(row.left() + 145.), "Preflop table", None)
            {
                return true;
            }
            if button(ui, row.with_min_x(row.right() - 120.), "Try again", None) {
                self.screen = Screen::First;
                ui.ctx().request_discard("Restart lesson");
            }
            return false;
        }
        let Screen::Ready(study) = &mut self.screen else {
            return self.edit(ui, row, area, gap);
        };
        // The same game has identical action, draw and hand order. Replay
        // the public choices with fresh reaches from the new strategy.
        if let Some(old) = self.saved.take()
            && old.same_game(&self.draft)
        {
            for (i, frame) in old.line.iter().enumerate() {
                if i > 0 {
                    // A new policy can give a previously dealt card zero mass.
                    if let Page::Deal(choices) = &study.line[i - 1].page
                        && !choices[frame.via].available
                    {
                        break;
                    }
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
        if self.draft.mode == Mode::Cash {
            let (challenge, practicing) = match visit.as_deref_mut() {
                Some(v) => (&mut v.challenge, v.trial.is_some()),
                None => (&mut self.challenge, study.trial.is_some()),
            };
            if !practicing && rare::show(challenge, &mut self.rare, ui, row, area, gap) {
                return false;
            }
        }
        if let Some(visit) = visit {
            visit.show(study, ui, row, area, gap);
            return false;
        }
        if study.trial.is_some() {
            study.practice(ui, row, area, gap);
            return false;
        }
        if button(ui, row.with_max_x(row.left() + 145.), "Preflop table", None) {
            return true;
        }
        let Start::Blinds(draft) = &study.start else {
            unreachable!("The editor trains only from the blinds")
        };
        let (title, offset) = match draft.mode {
            Mode::Cash => ("Blinds to flop", 326.),
            Mode::Paths => ("Selected paths", 322.),
            Mode::Flops => ("Several flops", 304.),
            Mode::Fixed if study.lesson => ("Side pot lesson", 342.),
            Mode::Fixed => ("All streets", 290.),
        };
        heading(ui, row.left_center() + vec2(168., 0.), title, 19., TEXT);
        if draft.mode == Mode::Cash {
            label(
                ui,
                row.left_center() + vec2(offset, 0.),
                format_args!("5 selected paths   ·   {} legal deals", study.deals.len()),
                15.,
                BLUE,
            );
            study.show(ui, row, area, gap);
            return false;
        }
        let prizes = draft.prizes;
        let objective = if !prizes {
            "Chips"
        } else if draft.field.tickets {
            "Tickets"
        } else {
            "Prize ICM"
        };
        label(
            ui,
            row.left_center() + vec2(offset, 0.),
            format_args!("{objective}   ·   {}", study.summary),
            if draft.mode == Mode::Fixed { 15. } else { 14. },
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
            self.draft = *draft.clone();
            if switch {
                self.draft.prizes = !prizes;
            }
            if let Screen::Ready(old) = std::mem::replace(&mut self.screen, Screen::Edited) {
                self.saved = Some(old);
            }
            ui.ctx().request_discard("Edit all streets");
        } else {
            let offer = draft.mode == Mode::Fixed
                && !prizes
                && !study.guide
                && study.line.len() == 1
                && matches!(study.line[0].page, Page::Decision { .. });
            study.show(ui, row, area, gap);
            if offer && !study.guide && study.line.len() == 1 {
                let launch = rect(area.right() - 194., area.top() + 18., 176., 34.);
                if button(ui, launch, "Six-seat lesson", Some(MINT)) {
                    if study.lesson {
                        study.short_call().expect("the original six-seat game");
                    } else {
                        self.draft = Draft::lesson();
                        let draft = self.draft.clone();
                        let solving = Screen::launch(move |cancel| {
                            let mut lesson = draft.solve(cancel)?;
                            lesson.short_call()?;
                            Ok(lesson)
                        });
                        if let Screen::Ready(old) = std::mem::replace(&mut self.screen, solving) {
                            self.saved = Some(old);
                        }
                    }
                    ui.ctx().request_discard("Open the short call");
                    return false;
                }
            }
        }
        false
    }
}
