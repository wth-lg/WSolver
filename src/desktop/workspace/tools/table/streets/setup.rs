use super::{Explorer, Panel, Screen};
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
const PLACES: [&str; 3] = ["1st prize", "2nd prize", "3rd prize"];

#[derive(Clone)]
pub(super) struct Draft {
    stacks: [String; 3],
    ranges: [String; 3],
    flop: String,
    turn: String,
    rivers: String,
    pub(super) sizes: [String; 4],
    rounds: String,
    pub(super) prizes: bool,
    pub(super) payouts: [String; 3],
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            stacks: ["10", "16", "22"].map(String::from),
            ranges: ["AcAh", "KcKs,QdQs:0.5", "9s9c"].map(String::from),
            flop: "2c 3d 4h".into(),
            turn: "7s".into(),
            rivers: "8s, Kd:2, Kc, 9d:2, Qh".into(),
            sizes: ["4", "2", "2", "2"].map(String::from),
            rounds: "256".into(),
            prizes: false,
            payouts: ["60", "40", "0"].map(String::from),
        }
    }
}

fn number(value: &str, label: &str, min: u32, max: u32) -> Result<u32, String> {
    let value = value.trim();
    let digits = max.ilog10() as usize + 1;
    value
        .parse::<u32>()
        .ok()
        .filter(|v| value.len() <= digits && (min..=max).contains(v))
        .ok_or_else(|| format!("{label} needs a whole number from {min} to {max}."))
}

impl Draft {
    pub(super) fn same_game(&self, other: &Self) -> bool {
        self.stacks == other.stacks
            && self.ranges == other.ranges
            && self.flop == other.flop
            && self.turn == other.turn
            && self.rivers == other.rivers
            && self.sizes == other.sizes
    }

    pub(super) fn unit(&self) -> &'static str {
        if self.prizes { "prize units" } else { "chips" }
    }

    pub(super) fn ladder(&self) -> Result<Option<[f64; 3]>, String> {
        if !self.prizes {
            return Ok(None);
        }
        let mut ladder = [0.; 3];
        for (i, amount) in self.payouts.iter().enumerate() {
            ladder[i] = number(amount, PLACES[i], 0, 9999)? as f64;
        }
        if ladder[0] < ladder[1] || ladder[1] < ladder[2] {
            return Err("Enter prizes from highest to lowest. Equal prizes are allowed.".into());
        }
        Ok(Some(ladder))
    }

    pub(super) fn solve(self, cancel: &AtomicBool) -> Result<Explorer, String> {
        let [btn, sb, bb] = &self.stacks;
        let stacks = [
            number(btn, "Button stack", 1, 100)?,
            number(sb, "Small blind stack", 1, 100)?,
            number(bb, "Big blind stack", 2, 100)?,
        ];
        let [raise, flop, turn, river] = &self.sizes;
        let menu = |n| {
            vec![Menu {
                to: vec![n],
                all_in: false,
            }]
        };
        let game = Game {
            stacks: stacks.to_vec(),
            button: 0,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: menu(number(raise, "Raise to", 4, 100)?),
            allow_limps: true,
        };
        let post = Postflop {
            flop: menu(number(flop, "Flop bet", 2, 100)?),
            turn: menu(number(turn, "Turn bet", 2, 100)?),
            river: menu(number(river, "River bet", 2, 100)?),
        };
        let options = Options {
            threads: 3,
            max_iterations: number(&self.rounds, "Round limit", 1, 512)?,
            target_ticks: Some(TARGET),
            max_memory_mb: 32,
        };
        if self.ranges.iter().any(|r| r.len() > 256 || !r.is_ascii()) {
            return Err("Use up to 256 plain characters per range. Try AcAh, AdAs:0.5.".into());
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
        let ranges = self.ranges.each_ref().map(String::as_str);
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
        let tree = Tree::new(&game, &post, 5000)?;
        Explorer::train(self, stacks, tree, deals, rivers, options, cancel)
    }
}

impl Panel {
    pub(super) fn edit(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) -> bool {
        heading(ui, row.left_center(), "Edit game", 21., TEXT);
        label(
            ui,
            row.left_center() + vec2(143., 0.),
            "All streets   ·   Three seats   ·   Blinds 1 / 2   ·   No ante or rake",
            15.,
            MUTED,
        );
        if button(
            ui,
            rect(row.right() - 306., row.top(), 136., 34.),
            "Short stacks",
            None,
        ) {
            self.draft = Draft {
                stacks: ["6", "12", "16"].map(String::from),
                ranges: ["AA", "KcKs,QdQs:0.5", "9s9c"].map(String::from),
                flop: "2s 6d 8h".into(),
                turn: "Ts".into(),
                rivers: "Ac:3, 9d".into(),
                sizes: ["5", "3", "4", "2"].map(String::from),
                rounds: "128".into(),
                prizes: self.draft.prizes,
                payouts: self.draft.payouts.clone(),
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

        let left = area.with_max_x(area.left() + area.width() * 0.52);
        let side = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, side);
        let a = left.shrink(18.);
        let b = side.shrink(18.);
        let extra = (a.height() - 470.).clamp(0., 110.);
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
        let x = a.left();
        let y = a.top();
        heading(ui, pos2(x, y + 12.), "Starting seats", 20., TEXT);
        for (offset, title) in [(0., "Seat"), (134., "Chips"), (218., "Hands and weights")] {
            label(ui, pos2(x + offset, y + 50.), title, 14., MUTED);
        }
        let d = &mut self.draft;
        for (i, title) in ["1   Button", "2   Small blind", "3   Big blind"]
            .iter()
            .enumerate()
        {
            let top = y + 68. + i as f32 * (45. + extra * 0.10);
            heading(ui, pos2(x, top + 17.), title, 15., TEXT);
            field(
                ui,
                rect(x + 134., top, 70., 35.),
                ["Button stack", "Small blind stack", "Big blind stack"][i],
                &mut d.stacks[i],
            );
            field(
                ui,
                rect(x + 218., top, a.width() - 218., 35.),
                ["Button hands", "Small blind hands", "Big blind hands"][i],
                &mut d.ranges[i],
            );
        }
        paragraph(
            ui,
            a.with_min_y(y + 211. + extra * 0.30),
            "Start with 1–100 chips including blinds. Seat 3 needs at least 2. Use AcAh, AdAs:0.5 to give the second pair half the weight.",
            MUTED,
        );
        let y = y + 269. + extra * 0.65;
        heading(ui, pos2(x, y + 10.), "Selected board", 20., TEXT);
        let split = a.width() * 0.64;
        label(ui, pos2(x, y + 45.), "Flop", 14., MUTED);
        label(ui, pos2(x + split, y + 45.), "Turn", 14., MUTED);
        field(
            ui,
            rect(x, y + 60., split - 12., 35.),
            "Fixed flop",
            &mut d.flop,
        );
        field(
            ui,
            rect(x + split, y + 60., a.width() - split, 35.),
            "Fixed turn",
            &mut d.turn,
        );
        label(
            ui,
            pos2(x, y + 116.),
            "Rivers   ·   1–5 cards   ·   Relative weights 0.01–99",
            14.,
            MUTED,
        );
        field(
            ui,
            rect(x, y + 131., a.width(), 35.),
            "River choices",
            &mut d.rivers,
        );
        paragraph(
            ui,
            a.with_min_y(y + 176.),
            "8s, Kd:2 gives the king double weight. Blocked deals drop out.",
            BLUE,
        );

        let x = b.left();
        let y = b.top();
        heading(ui, pos2(x, y + 12.), "Bet sizes in chips", 20., TEXT);
        let w = (b.width() + 10.) / 4.;
        for (i, title) in ["Raise to", "Flop bet", "Turn bet", "River bet"]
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
            "One raise to 4–100, then one bet of 2–100 per street. Betting the full stack goes all-in. Larger bets are skipped.",
            MUTED,
        );
        let y = y + 151. + extra * 0.35;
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
            let width = (b.width() + 10.) / 3.;
            for (i, title) in PLACES.iter().enumerate() {
                let left = x + i as f32 * width;
                label(ui, pos2(left, y + 54.), title, 14., MUTED);
                field(
                    ui,
                    rect(left, y + 68., width - 10., 35.),
                    title,
                    &mut d.payouts[i],
                );
            }
            label(
                ui,
                pos2(x, y + 121.),
                "Only these seats compete. Enter 0–9999 per place, highest first.",
                14.,
                MUTED,
            );
        } else {
            paragraph(
                ui,
                b.with_min_y(y + 59.),
                "Play for the biggest expected chip gain. Switch to Prize ICM to see how tournament payouts affect the same decisions.",
                MUTED,
            );
        }
        let y = y + 147. + extra * 0.30;
        label(ui, pos2(x, y + 17.), "Rounds (1–512)", 15., TEXT);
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
            "Up to 64 hand and river combinations before blockers. Three workers share 32 MiB for planning and 32 MiB for training.",
            MUTED,
        );
        let note = b.with_min_y(b.bottom() - 89.).with_max_y(b.bottom() - 41.);
        if let Screen::Error(message) = &self.screen {
            paragraph(ui, note, message, CORAL);
        } else {
            paragraph(
                ui,
                note,
                if self.saved.as_ref().is_some_and(|s| s.draft.same_game(d)) {
                    "Solve to compare this line. Cancel keeps the last result."
                } else {
                    "These boards shape play from the blinds. Solving this setup starts a new line."
                },
                BLUE,
            );
        }
        let y = b.bottom() - 40.;
        if button(ui, rect(x, y, 110., 40.), "Cancel", None) {
            ui.ctx().request_discard("Discard edits");
            if let Some(study) = self.saved.take() {
                self.screen = Screen::Ready(study);
            } else {
                *self = Self::default();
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
