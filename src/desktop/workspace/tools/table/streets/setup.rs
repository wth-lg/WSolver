use super::{Boards, Explorer, Panel, Screen, Start, field::Settings, flops};
use crate::desktop::fields;
use crate::desktop::paint::*;
use chop_solver::cards::{card_name, parse_board, parse_card};
use eframe::egui::pos2;
use eframe::egui::{Rect, Ui, vec2};
use std::sync::atomic::AtomicBool;
use wsolver::table::deals::streets::{Street, estimate, exact};
use wsolver::table::{
    Game, Menu,
    streets::{Postflop, Tree},
    train::Options,
};

pub(super) const TARGET: f64 = 0.001;

pub(super) fn role(seats: usize, i: usize) -> (&'static str, &'static str) {
    match (seats, i) {
        (2, 0) => ("Button / SB", "BTN/SB"),
        (_, 0) => ("Button", "BTN"),
        (2, 1) | (_, 2) => ("Big blind", "BB"),
        (_, 1) => ("Small blind", "SB"),
        _ => match seats - i {
            1 => ("Cutoff", "CO"),
            2 => ("Hijack", "HJ"),
            _ => ("Under the gun", "UTG"),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Fixed,
    Flops,
    Paths,
    Cash,
}

#[derive(Clone)]
pub(super) struct Draft {
    pub(super) mode: Mode,
    pub(super) seats: usize,
    stacks: [String; 6],
    ranges: [String; 6],
    flop: String,
    turn: String,
    rivers: String,
    pub(super) sizes: [String; 4],
    rounds: String,
    pub(super) prizes: bool,
    pub(super) field: Settings,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            mode: Mode::Fixed,
            seats: 3,
            stacks: ["10", "16", "22", "2", "2", "2"].map(String::from),
            ranges: ["AcAh", "KcKs,QdQs:0.5", "9s9c", "JcJh", "TcTh", "6c6h"].map(String::from),
            flop: "2c 3d 4h".into(),
            turn: "7s".into(),
            rivers: "8s, Kd:2, Kc, 9d:2, Qh".into(),
            sizes: ["4", "2", "2", "2"].map(String::from),
            rounds: "256".into(),
            prizes: false,
            field: Settings::default(),
        }
    }
}

pub(super) fn number(value: &str, label: &str, min: u32, max: u32) -> Result<u32, String> {
    let value = value.trim();
    let digits = max.ilog10() as usize + 1;
    value
        .parse::<u32>()
        .ok()
        .filter(|v| value.len() <= digits && (min..=max).contains(v))
        .ok_or_else(|| format!("{label} needs a whole number from {min} to {max}."))
}

impl Draft {
    pub(super) fn flops(three: bool) -> Self {
        let mut d = Self {
            mode: Mode::Flops,
            sizes: ["4", "2", "0", "0"].map(String::from),
            rounds: "4096".into(),
            ..Self::default()
        };
        if three {
            d.stacks[..3].fill("14".into());
            d.ranges[..3]
                .clone_from_slice(&["QhQs,AcAh:0.25", "KcKs,7c2d", "9s9c"].map(String::from));
            d.rounds = "256".into();
            d.flop = "2c3d4h, KcTh8h:0.5".into();
            d.prizes = true;
        } else {
            d.seats = 2;
            d.stacks[..2].fill("20".into());
            d.ranges[..2].clone_from_slice(&["AsAd,QhJh", "KcKs,8d8s"].map(String::from));
            d.flop = "7c6d2h, KhTd4d, 8c8h3s".into();
        }
        d
    }

    pub(super) fn lesson() -> Self {
        Self {
            seats: 6,
            stacks: ["4", "3", "4", "4", "4", "4"].map(String::from),
            ranges: ["QcQd", "AsAd", "KcKd", "JcJd", "KsKh,6c6d:0.5", "TcTd"].map(String::from),
            flop: "2c 3d 7h".into(),
            turn: "8s".into(),
            rivers: "9c, Ks:2".into(),
            sizes: ["0", "2", "0", "2"].map(String::from),
            rounds: "32".into(),
            ..Self::default()
        }
    }

    pub(super) fn cash() -> Self {
        Self {
            mode: Mode::Cash,
            seats: 2,
            stacks: ["8", "8", "", "", "", ""].map(String::from),
            ranges: ["AsAd,KcKd", "AsQc,9s9d", "", "", "", ""].map(String::from),
            flop: "2c7d9hJc3s:2, 2c7d9hQcKh, 2c7d9hAsKs, Ac4h6s2dJh, Ac4h6s9dQh".into(),
            sizes: ["0", "2", "0", "0"].map(String::from),
            rounds: "4096".into(),
            ..Self::default()
        }
    }

    fn paths() -> Self {
        Self {
            mode: Mode::Paths,
            stacks: ["12", "2", "12", "2", "2", "2"].map(String::from),
            ranges: ["AhAd", "JsJc", "KhKd", "", "", ""].map(String::from),
            flop: "2c6d8h7sJd, 2c6d8h7s9h:3, 2c6d8hJd7s:2".into(),
            sizes: ["0", "0", "2", "2"].map(String::from),
            ..Self::default()
        }
    }

    pub(super) fn hint(&self) -> Option<&'static str> {
        if self.mode == Mode::Cash {
            Some(
                "Try Call 1 (a limp), then Check. Choose the ace-high flop, Bet 2 and Call 2 to see how the turn odds change.",
            )
        } else if self.mode == Mode::Paths {
            self.same_game(&Self::paths()).then_some("Call 2, call 1 all-in, then check. Deal the flop to compare the two turns. The flop checks through.")
        } else if self.mode == Mode::Flops {
            let three = self.seats == 3;
            self.same_game(&Self::flops(three)).then_some(if three {
                "Call 2, fold, then check. Compare the king-high flop before play and after the small blind folds."
            }else{
                "Raise to 4, then call 2 to compare three flops. To see the odds change, try Edit game and the three-player example."
            })
        } else if self.same_game(&Self::lesson()) {
            Some(
                "Call around to the big blind, then check. On the flop, check and bet 2. The small blind has only 1 left.",
            )
        } else {
            self.same_game(&Self::default()).then_some("Try both objectives on this hand. To compare rivers, raise to 4, call twice and check around twice.")
        }
    }

    pub(super) fn same_game(&self, other: &Self) -> bool {
        self.mode == other.mode
            && self.seats == other.seats
            && self.stacks[..self.seats] == other.stacks[..self.seats]
            && self.ranges[..self.seats] == other.ranges[..self.seats]
            && self.flop == other.flop
            && self.turn == other.turn
            && self.rivers == other.rivers
            && self.sizes == other.sizes
    }

    pub(super) fn unit(&self) -> &'static str {
        if !self.prizes {
            "chips"
        } else if self.field.tickets {
            "tickets"
        } else {
            "prize units"
        }
    }

    fn set_seats(&mut self, seats: usize) {
        // Keep the big blind in both path layouts. Only the separate small
        // blind leaves or returns when switching between two and three seats.
        if self.mode == Mode::Paths && self.seats != seats {
            self.ranges.swap(1, 2);
            self.stacks.swap(1, 2);
        }
        self.seats = seats;
    }

    pub(super) fn stacks(&self) -> Result<Vec<u32>, String> {
        let bb = if self.seats == 2 { 1 } else { 2 };
        self.stacks[..self.seats]
            .iter()
            .enumerate()
            .map(|(i, stack)| {
                number(
                    stack,
                    &format!("Seat {} stack", i + 1),
                    if i == bb { 2 } else { 1 },
                    100,
                )
            })
            .collect()
    }

    pub(super) fn solve(self, cancel: &AtomicBool) -> Result<Explorer, String> {
        let stacks = self.stacks()?;
        let [raise, flop, turn, river] = &self.sizes;
        let menu = |value: &str, label: &str, min| -> Result<_, String> {
            if value.trim() == "0" {
                return Ok(Vec::new());
            }
            let size = number(value, label, min, 100).map_err(|_| {
                format!("{label} needs 0 (off) or a whole number from {min} to 100.")
            })?;
            Ok(vec![Menu {
                to: vec![size],
                all_in: false,
            }])
        };
        let game = Game {
            stacks,
            button: 0,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: menu(raise, "Raise to", 4)?,
            allow_limps: true,
        };
        let post = Postflop {
            flop: menu(flop, "Flop bet", 2)?,
            turn: menu(turn, "Turn bet", 2)?,
            river: menu(river, "River bet", 2)?,
        };
        let options = Options {
            threads: 3,
            max_iterations: number(
                &self.rounds,
                "Round limit",
                1,
                if self.mode != Mode::Fixed { 4096 } else { 512 },
            )?,
            target_ticks: Some(TARGET),
            max_memory_mb: 32,
        };
        let ranges = &self.ranges[..self.seats];
        if ranges.iter().any(|r| r.len() > 256 || !r.is_ascii()) {
            return Err("Use up to 256 plain characters per range. Try AcAh, AdAs:0.5.".into());
        }
        if self.mode != Mode::Fixed {
            let (tree, deals, boards) = flops::build(
                &game,
                &post,
                ranges,
                &self.flop,
                self.mode,
                options.threads,
                cancel,
            )?;
            return Explorer::train(
                Start::Blinds(Box::new(self)),
                game.stacks,
                tree,
                deals,
                Boards::Selected(boards),
                options,
                cancel,
            );
        }
        if self.flop.len() > 32 || !parse_board(&self.flop).is_ok_and(|cards| cards.len() == 3) {
            return Err("Use three different flop cards, like 2c 3d 4h.".into());
        }
        let turn = parse_card(self.turn.trim()).map_err(|_| "Use one turn card, like 7s.")?;
        if self.rivers.len() > 64 || self.rivers.split(',').count() > 5 {
            return Err("Use 1–5 rivers in up to 64 characters, like 8s, Kd:2.".into());
        }
        let mut rivers = Vec::new();
        let mut boards = Vec::new();
        for item in self.rivers.split(',') {
            let (name, weight) = item.split_once(':').unwrap_or((item, "1"));
            let card = parse_card(name.trim())
                .map_err(|_| "Separate river cards with commas, like 8s, Kd:2.")?;
            if rivers.iter().any(|&(c, _)| c == card) {
                return Err("List each river only once.".into());
            }
            let weight = weight
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|w| (0.01..=99.).contains(w) && (*w * 100.).round() / 100. == *w)
                .ok_or("Use river weights from 0.01 to 99 with up to two decimal places.")?;
            rivers.push((card, weight));
            boards.push((
                format!("{}{}{}", self.flop, card_name(turn), card_name(card)),
                weight,
            ));
        }
        let boards = boards
            .iter()
            .map(|(b, w)| (b.as_str(), *w))
            .collect::<Vec<_>>();
        let ranges = ranges.iter().map(String::as_str).collect::<Vec<_>>();
        let count = estimate(&ranges, &boards)?.candidates;
        if count > 64 {
            return Err(format!(
                "{count} hand and river combinations exceed 64. Try fewer rivers or specific hands like AcAh instead of AA."
            ));
        }
        let deals = exact(&ranges, &boards, options.threads, cancel)
            .map_err(|err| format!("{err} Check for cards shared by two seats or the board."))?
            .ok_or("Stopped")?;
        rivers.retain(|&(card, _)| deals.iter().any(|s| s.board(Street::River)[4] == card));
        let tree = Tree::new(&game, &post, 5000).map_err(|err| match err {
            "betting tree exceeds node budget" => "Over 5,000 nodes. Try 0 for Raise to, Flop bet and Turn bet, or load Six seats for shorter stacks.",
            _ => err,
        })?;
        let rivers = rivers
            .into_iter()
            .map(|(card, w)| (card, format!("Weight {w}")))
            .collect();
        Explorer::train(
            Start::Blinds(Box::new(self)),
            game.stacks,
            tree,
            deals,
            Boards::Rivers(rivers),
            options,
            cancel,
        )
    }
}

impl Panel {
    fn street_examples(&mut self, ui: &Ui, row: Rect) {
        right(
            ui,
            row.right_center() - vec2(452., 0.),
            "Examples",
            14.,
            MUTED,
        );
        if button(
            ui,
            rect(row.right() - 436., row.top(), 120., 34.),
            "Six seats",
            None,
        ) {
            self.draft = Draft {
                seats: 6,
                stacks: ["6", "8", "4", "2", "2", "2"].map(String::from),
                rivers: "Jd, Kd:2, Kc, Td, 6d".into(),
                rounds: "64".into(),
                prizes: self.draft.prizes,
                ..Draft::default()
            };
            self.screen = Screen::Edited;
        }
        if button(
            ui,
            rect(row.right() - 306., row.top(), 136., 34.),
            "Short stacks",
            None,
        ) {
            self.draft = Draft {
                mode: Mode::Fixed,
                seats: 3,
                stacks: ["6", "12", "16", "2", "2", "2"].map(String::from),
                ranges: ["AA", "KcKs,QdQs:0.5", "9s9c", "JcJh", "TcTh", "6c6h"].map(String::from),
                flop: "2s 6d 8h".into(),
                turn: "Ts".into(),
                rivers: "Ac:3, 9d".into(),
                sizes: ["5", "3", "4", "2"].map(String::from),
                rounds: "128".into(),
                prizes: self.draft.prizes,
                field: self.draft.field.clone(),
            };
            self.screen = Screen::Edited;
        }
        if button(
            ui,
            rect(row.right() - 160., row.top(), 160., 34.),
            "Restore example",
            None,
        ) {
            self.draft = Draft::default();
            self.screen = Screen::Edited;
        }
    }

    pub(super) fn edit(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) -> bool {
        heading(ui, row.left_center(), "Edit game", 21., TEXT);
        label(
            ui,
            row.left_center() + vec2(143., 0.),
            "Blinds 1 / 2   ·   No ante or rake",
            15.,
            MUTED,
        );
        let several = self.draft.mode != Mode::Fixed;
        if several {
            for (example, title, offset) in [
                (Draft::paths as fn() -> Draft, "Selected paths", 504.),
                (|| Draft::flops(false), "Two players", 334.),
                (|| Draft::flops(true), "Three · Prize ICM", 164.),
            ] {
                if button(
                    ui,
                    rect(row.right() - offset, row.top(), 164., 34.),
                    title,
                    None,
                ) {
                    self.draft = example();
                    self.screen = Screen::Edited;
                    ui.ctx().request_discard("Load flop example");
                }
            }
            right(
                ui,
                row.right_center() - vec2(520., 0.),
                "Examples",
                14.,
                MUTED,
            );
        } else {
            self.street_examples(ui, row);
        }
        let left = area.with_max_x(area.left() + area.width() * 0.52);
        let side = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, side);
        let a = left.shrink(18.);
        let b = side.shrink(18.);
        let extra = (a.height() - 470.).clamp(0., 110.);
        let x = a.left();
        let y = a.top();
        let d = &mut self.draft;
        let paths = d.mode == Mode::Paths;
        heading(ui, pos2(x, y + 12.), "Starting seats", 20., TEXT);
        let max_seats = if several { 3 } else { 6 };
        for count in 2..=max_seats {
            let at = a.right() - (max_seats + 1 - count) as f32 * 55.;
            if button(
                ui,
                rect(at, y - 4., 48., 32.),
                &count.to_string(),
                (count == d.seats).then_some(BLUE),
            ) {
                d.set_seats(count);
                self.screen = Screen::Edited;
                ui.ctx().request_discard("Change seat count");
            }
        }
        let mut field = |ui: &mut Ui, r: Rect, id: &str, v: &mut String| {
            if fields::input(ui, r, id, v, false) {
                self.screen = Screen::Edited;
                if v.len() > 256 {
                    *v = String::new();
                    self.screen =
                        Screen::Error(format!("{id} exceeded 256 bytes. Enter a shorter value."));
                }
            }
        };
        let dense = d.seats > 4;
        let height = if dense { 31. } else { 35. };
        let spacing = (172. / (d.seats - 1) as f32).min(45.) + extra * 0.08;
        for (offset, title) in [(0., "Seat"), (134., "Chips"), (218., "Hands and weights")] {
            label(ui, pos2(x + offset, y + 46.), title, 14., MUTED);
        }
        for i in 0..d.seats {
            let top = y + 60. + i as f32 * spacing;
            let seat = i + 1;
            heading(
                ui,
                pos2(x, top + height / 2.),
                format_args!("{seat}   {}", role(d.seats, i).0),
                15.,
                TEXT,
            );
            field(
                ui,
                rect(x + 134., top, 70., height),
                &format!("Seat {seat} stack"),
                &mut d.stacks[i],
            );
            field(
                ui,
                rect(x + 218., top, a.width() - 218., height),
                &format!("Seat {seat} hands"),
                &mut d.ranges[i],
            );
        }
        let help = y + 60. + (d.seats - 1) as f32 * spacing + height + 7.;
        paragraph(
            ui,
            a.with_min_y(help),
            "Stacks include blinds. Use 1–100 chips, at least 2 for the big blind. AcAh, AdAs:0.5 gives the second pair half the weight.",
            MUTED,
        );
        let y = (help + 42.).max(y + 269. + extra * 0.65);
        if several {
            let title = if paths {
                "Flop, turn and river"
            } else {
                "Selected flops"
            };
            heading(ui, pos2(x, y + 10.), title, 20., TEXT);
            label(
                ui,
                pos2(x, y + 41.),
                if paths {
                    "List 1–3 five-card paths, separated by commas."
                } else {
                    "List 1–3 flops. Give a flop half weight with KcTh8h:0.5."
                },
                14.,
                MUTED,
            );
            field(ui, rect(x, y + 57., a.width(), 36.), title, &mut d.flop);
            paragraph(
                ui,
                a.with_min_y(y + 105.),
                if paths {
                    "In 2c6d8h7s9h:3 the turn is 7s and the river is 9h. The whole path gets weight 3 instead of 1. Only listed paths count. Blocked deals drop out."
                } else {
                    "Flops start at weight 1. Conflicting cards remove deals. Only these flops shape preflop choices. All legal turns and rivers run out without betting."
                },
                BLUE,
            );
        } else {
            heading(ui, pos2(x, y + 10.), "Selected board", 20., TEXT);
            let y = if dense { y - 11. } else { y };
            let split = a.width() * 0.64;
            label(ui, pos2(x, y + 45.), "Flop", 14., MUTED);
            label(ui, pos2(x + split, y + 45.), "Turn", 14., MUTED);
            field(
                ui,
                rect(x, y + 58., split - 12., height),
                "Fixed flop",
                &mut d.flop,
            );
            field(
                ui,
                rect(x + split, y + 58., a.width() - split, height),
                "Fixed turn",
                &mut d.turn,
            );
            label(
                ui,
                pos2(x, y + 69. + height),
                "Rivers   ·   1–5 cards   ·   Relative weights 0.01–99",
                14.,
                MUTED,
            );
            field(
                ui,
                rect(x, y + 82. + height, a.width(), height),
                "River choices",
                &mut d.rivers,
            );
            paragraph(
                ui,
                a.with_min_y(y + 89. + 2. * height),
                "8s, Kd:2 gives the king double weight. Blocked deals drop out.",
                BLUE,
            );
        }
        let x = b.left();
        let y = b.top();
        heading(ui, pos2(x, y + 12.), "Bet sizes in chips", 20., TEXT);
        let sizes = if d.mode == Mode::Flops { 2 } else { 4 };
        let w = (b.width() + 10.) / sizes as f32;
        for (i, title) in ["Raise to", "Flop bet", "Turn bet", "River bet"][..sizes]
            .iter()
            .enumerate()
        {
            let left = x + i as f32 * w;
            label(ui, pos2(left, y + 44.), title, 14., MUTED);
            field(
                ui,
                rect(left, y + 58., w - 10., 35.),
                title,
                &mut d.sizes[i],
            );
        }
        paragraph(
            ui,
            b.with_min_y(y + 102.),
            if d.mode == Mode::Flops {
                "One raise to 4–100 and one flop bet of 2–100. Use 0 to turn either off. Sizes above a stack are skipped."
            } else {
                "One raise to 4–100, then one bet of 2–100 per street. Use 0 for no raise or to check a street through. Betting your last chip is all-in. Larger sizes are skipped."
            },
            MUTED,
        );
        let y = y + 163. + extra * 0.35;
        heading(ui, pos2(x, y + 17.), "Solve for", 19., TEXT);
        let previous = d.prizes;
        for (prizes, title, offset) in [(false, "Chips", 252.), (true, "Prize ICM", 122.)] {
            if button(
                ui,
                rect(b.right() - offset, y, 122., 35.),
                title,
                (prizes == d.prizes).then_some(BLUE),
            ) {
                d.prizes = prizes;
                ui.ctx().request_discard("Switch solve objective");
            }
        }
        if d.prizes {
            if button(ui, rect(x, y + 47., 174., 35.), "Tournament field", None) {
                self.edit_field = Some(d.field.clone());
                ui.ctx().request_discard("Edit tournament field");
                return false;
            }
            match d.field.values(d.seats) {
                Ok((outside, prizes)) => {
                    right(
                        ui,
                        pos2(b.right(), y + 64.),
                        format!("{} dealt   ·   {} outside", d.seats, outside.len()),
                        15.,
                        TEXT,
                    );
                    label(ui, pos2(x, y + 105.), d.field.awards(&prizes), 14., MINT);
                }
                Err(problem) => paragraph(ui, b.with_min_y(y + 90.), problem, CORAL),
            }
        } else {
            paragraph(
                ui,
                b.with_min_y(y + 59.),
                match d.seats {
                    2 => {
                        "The button posts the small blind and acts first preflop. The big blind acts first after the flop."
                    }
                    3 => {
                        "Play for the biggest expected chip gain. Switch to Prize ICM to see how tournament payouts affect the same decisions."
                    }
                    _ => {
                        "Seat 4 acts first preflop. After the flop, play starts left of the button. Use short stacks or fewer bets to fit 5,000 nodes."
                    }
                },
                MUTED,
            );
        }
        let y = y + 135. + extra * 0.30;
        label(
            ui,
            pos2(x, y + 17.),
            if several {
                "Rounds (1–4096)"
            } else {
                "Rounds (1–512)"
            },
            15.,
            TEXT,
        );
        field(
            ui,
            rect(x + 121., y, 74., 35.),
            "Round limit",
            &mut d.rounds,
        );
        if previous != d.prizes {
            self.screen = Screen::Edited;
        }
        right(
            ui,
            pos2(b.right(), y + 17.),
            format_args!("Mean gain target  {TARGET} {}", d.unit()),
            14.,
            TEXT,
        );
        paragraph(
            ui,
            b.with_min_y(y + 43.),
            if paths {
                "Up to 4,096 deals before blockers and 5,000 nodes. Plan and solve each get 32 MiB and 500M work units."
            } else if several {
                "Up to 32,768 deals before blockers, counting all turns and rivers. Plan and solve each get 32 MiB and 500M work units."
            } else {
                "Up to 64 hand and river combinations before blockers and 5,000 nodes. Plan and solve each get 32 MiB and 500M work units."
            },
            MUTED,
        );
        let note = b.with_min_y(b.bottom() - 89.).with_max_y(b.bottom() - 41.);
        if let Screen::Error(message) = &self.screen {
            paragraph(ui, note, message, CORAL);
        } else {
            paragraph(
                ui,
                note,
                if several && d.seats == 2 && d.prizes && d.field.outside.trim().is_empty() {
                    "With two seats, prize changes scale with chips. Try the three-player example to see tournament pressure."
                } else if self.saved.as_ref().is_some_and(|s| s.same_game(d)) {
                    "Solve to compare this line. Cancel keeps the last result. Satellite opens a separate river question."
                } else if d.seats > 3 {
                    "If the game is too large, try shorter stacks or turn off a bet. Solving starts a new line."
                } else {
                    "These boards shape play from the blinds. Solving this setup starts a new line."
                },
                BLUE,
            );
        }
        let y = b.bottom() - 40.;
        if button(ui, rect(x + 120., y, 132., 40.), "Satellite", None) {
            self.satellite = Screen::launch(super::satellite::compare);
            ui.ctx().request_discard("Open satellite example");
        } else if button(ui, rect(x, y, 110., 40.), "Cancel", None) {
            ui.ctx().request_discard("Discard edits");
            if let Some(study) = self.saved.take() {
                self.screen = Screen::Ready(study);
            } else {
                *self = if several {
                    Self::flops()
                } else {
                    Self::default()
                };
                return true;
            }
        } else if button(
            ui,
            rect(b.right() - 160., y, 160., 40.),
            "Solve game",
            Some(MINT),
        ) {
            self.start();
            ui.ctx().request_discard("Solve edited table");
        }
        false
    }
}
