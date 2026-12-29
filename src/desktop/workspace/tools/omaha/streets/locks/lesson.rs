mod odds;
use super::{Job, Sheet, Solved, Spot, Step, announce, cards, shortcut};
use crate::desktop::paint::*;
use chop_solver::cards::parse_board;
use eframe::egui::*;
pub(super) use odds::Odds;
use wsolver::{
    equity::omaha::{
        parse_hand,
        postflop::navigation::{Next, UpdateOrder},
    },
    pot_limit::{Action, Menu, Round, Street},
};

const QUEENS: &str = "QhQdJh3s";
const KINGS: &str = "KhKs9h8d";
const DRAW: &str = "QcJs9s8c";
const BOARD: &str = "KcTd7h4s2c";

pub(in super::super) struct Lesson {
    spot: Spot,
    rate: u8,
    job: Option<Job<Solved>>,
    active: Option<(Solved, Sheet)>,
    error: Option<String>,
}

impl Default for Lesson {
    fn default() -> Self {
        let mut spot = Spot::new(Street::River);
        spot.game.pot = 100;
        spot.game.stacks = [500; 2];
        spot.game.river = Round {
            open: [
                Menu::default(),
                Menu {
                    percent: vec![100],
                    all_in: false,
                },
            ],
            ..Default::default()
        };
        spot.hands = [QUEENS.into(), format!("{KINGS},{DRAW}")];
        spot.board = BOARD.into();
        spot.training.order = UpdateOrder::Alternating;
        spot.training.method = crate::desktop::model::Compact::PdcfrPlus;
        spot.target = 0.0001;
        Self {
            spot,
            rate: 25,
            job: None,
            active: None,
            error: None,
        }
    }
}

impl Lesson {
    fn start(&self, ui: &Ui, game: Solved) -> Result<(Solved, Sheet), String> {
        let line = [Step::Play(0, Action::Check)];
        let p = game.chips.replay(&line)?;
        let Next::Act {
            seat,
            actions,
            hands,
        } = &p.next
        else {
            return Err("The bettor needs the river decision.".into());
        };
        let drawing = parse_hand(DRAW)?;
        let draw = hands
            .iter()
            .position(|h| drawing.iter().all(|c| h.combo.cards.contains(c)))
            .ok_or("Missing draw.")?;
        if *seat != 1
            || hands.len() != 2
            || !parse_hand(KINGS)?
                .iter()
                .all(|c| hands[1 - draw].combo.cards.contains(c))
            || !actions
                .iter()
                .map(|a| a.0)
                .eq([Action::Check, Action::Bet(100)])
        {
            return Err("This example needs two hands and one pot-sized bet.".into());
        }
        let mut sheet = Sheet::new(&line, *seat, actions, hands, draw, &p);
        sheet.board = game.visible(p.board, &mut [0; 5]).to_vec();
        Example {
            draw,
            rate: self.rate,
        }
        .apply(&mut sheet, ui, &self.spot);
        Ok((game, sheet))
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) -> bool {
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match result.and_then(|game| self.start(ui, game)) {
                Ok(pair) => self.active = Some(pair),
                Err(e) => self.error = Some(e),
            }
        }
        if let Some((game, sheet)) = &mut self.active {
            if !sheet.show(ui, body, gap, &self.spot, game) {
                if let Some(at) = sheet.example {
                    self.rate = at.rate;
                }
                self.active = None;
                ui.ctx().request_discard("Back to the Omaha example");
            }
            return true;
        }
        let left = body.with_max_x(body.center().x - gap * 0.5);
        let right_pane = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_pane);
        self.table(ui, left.shrink(24.));
        self.controls(ui, right_pane.shrink(24.))
    }

    fn table(&self, ui: &Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        let d = (r.height() - 494.).clamp(0., 180.);
        let w = ((r.width() - 90.) / 8.).min(40. + d * 0.04);
        let board = parse_board(BOARD).unwrap();
        let hero = parse_hand(QUEENS).unwrap();
        let kings = parse_hand(KINGS).unwrap();
        let draw = parse_hand(DRAW).unwrap();
        heading(ui, pos2(x, y + 11.), "Omaha  ·  River", 17., MINT);
        right(
            ui,
            pos2(r.right(), y + 11.),
            "100 chips in the pot",
            15.,
            TEXT,
        );
        let felt = rect(x, y + 42., r.width(), 109. + d * 0.24);
        ui.painter().rect_filled(felt, 16, rgb(14, 51, 55));
        outline(ui, felt, 16, rgb(35, 78, 81));
        let card_w = ((felt.height() - 30.) / 1.36).min((felt.width() - 68.) / 5.);
        cards(
            ui,
            felt.center() - vec2((5. * card_w + 28.) * 0.5, card_w * 0.68),
            card_w,
            &board,
            &[],
        );
        let hand_y = felt.bottom() + 29. + d * 0.1;
        heading(ui, pos2(x, hand_y), "Your hand", 17., TEXT);
        cards(ui, pos2(x, hand_y + 21.), w, &hero, &[]);
        let info_x = r.center().x + 10.;
        heading(ui, pos2(info_x, hand_y + 38.), "Pair of queens", 16., TEXT);
        label(ui, pos2(info_x, hand_y + 64.), "You check.", 15., MUTED);
        let op_y = hand_y + 121. + d * 0.18;
        heading(ui, pos2(x, op_y), "What your opponent can hold", 17., TEXT);
        label(
            ui,
            pos2(x, op_y + 27.),
            "Before the bet, both hands are equally likely.",
            15.,
            MUTED,
        );
        for (sx, name, hand, rate) in [
            (x, "Three kings", kings, 100),
            (info_x, "Missed draw", draw, self.rate),
        ] {
            cards(ui, pos2(sx, op_y + 53.), w, &hand, &[]);
            let at = op_y + 74. + w * 1.36;
            heading(ui, pos2(sx, at), name, 16., TEXT);
            label(
                ui,
                pos2(sx, at + 24.),
                format!("Bets {rate}% of the time"),
                15.,
                if rate == 100 { GOLD } else { MINT },
            );
        }
        readout(ui, r, "Omaha lock example", || {
            format!(
                "Omaha river. Pot 100 chips. Board {}. You check with {}. Opponent starts equally often with {} or {}. Three kings always bet. The missed draw bets {}%.",
                card_names(&board),
                card_names(&hero),
                card_names(&kings),
                card_names(&draw),
                self.rate
            )
        });
    }

    fn controls(&mut self, ui: &Ui, r: Rect) -> bool {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 12.), "Should queens call 100?", 24., TEXT);
        let question = "Your opponent bets the pot. You win 200 chips if you catch a bluff and lose 100 if you call against kings.";
        paragraph(ui, rect(x, y + 50., r.width(), 64.), question, TEXT);
        let box_r = rect(x, y + 123., r.width(), 79.);
        ui.painter().rect_filled(box_r, 10, WELL);
        label(
            ui,
            box_r.min + vec2(15., 22.),
            "How often do you need to win?",
            15.,
            MUTED,
        );
        heading(ui, box_r.min + vec2(15., 53.), "1 in 3 calls", 20., GOLD);
        heading(
            ui,
            pos2(x, y + 241.),
            "How often does the draw bluff?",
            17.,
            TEXT,
        );
        if let Some(n) = rates(
            ui,
            rect(x, y + 266., r.width(), 39.),
            Some(f64::from(self.rate) / 100.),
            self.job.is_none(),
        ) {
            self.rate = n;
            ui.ctx().request_discard("Adjust Omaha bluff rate");
        }
        let tip=self.error.as_deref().unwrap_or("What share of all bets are bluffs? Solve once with both players free and again with these two hands fixed.");
        let why = rect(x, y + 326., r.width(), 78.);
        paragraph(
            ui,
            why,
            tip,
            if self.error.is_some() { CORAL } else { MUTED },
        );
        announce(ui, why, || {
            format!("{question} You need to win one in three. {tip}")
        });
        let bottom = r.with_min_y(r.bottom() - 43.);
        if self.job.is_some() {
            if button(ui, bottom, "Stop example", None) || shortcut(ui, Key::Escape) {
                self.job = None;
            }
        } else {
            if button(
                ui,
                bottom.with_max_x(x + r.width() * 0.42),
                "Close example",
                None,
            ) || shortcut(ui, Key::Escape)
            {
                return false;
            }
            if button(
                ui,
                bottom.with_min_x(x + r.width() * 0.42 + 10.),
                "Solve the call",
                Some(MINT),
            ) {
                self.error = None;
                let spot = self.spot.clone();
                match Job::spawn(ui.ctx().clone(), move |cancel| {
                    spot.solve(cancel, &Default::default())
                }) {
                    Ok(job) => self.job = Some(job),
                    Err(e) => self.error = Some(e),
                }
                ui.ctx().request_discard("Solve the Omaha example");
            }
        }
        true
    }
}

fn rates(ui: &Ui, r: Rect, selected: Option<f64>, enabled: bool) -> Option<u8> {
    let width = (r.width() - 32.) / 5.;
    let mut choice = None;
    for (i, n) in [0, 25, 50, 75, 100].into_iter().enumerate() {
        let at = rect(
            r.left() + i as f32 * (width + 8.),
            r.top(),
            width,
            r.height(),
        );
        let active = selected == Some(f64::from(n) / 100.);
        let text = format!("{n}%");
        let b = button_response(ui, at, &text, active.then_some(MINT));
        b.widget_info(|| {
            WidgetInfo::selected(
                Role::Button,
                b.enabled() && enabled,
                active,
                format!("Bluff {text}"),
            )
        });
        ui.ctx()
            .accesskit_node_builder(b.id, |node| node.set_selected(active));
        if b.clicked() && enabled {
            choice = Some(n);
        }
    }
    choice
}

#[derive(Clone, Copy)]
pub(super) struct Example {
    draw: usize,
    rate: u8,
}

impl Example {
    fn apply(self, sheet: &mut Sheet, ui: &Ui, source: &Spot) {
        let rate = f64::from(self.rate) / 100.;
        sheet.example = Some(self);
        sheet.hands.at = self.draw;
        sheet.hands.rows[1 - self.draw].fixed = Some(vec![0., 1.]);
        sheet.solve(ui, source, &[1. - rate, rate]);
        // Even at zero bluffs the strong hand bets. Show the caller.
        sheet.selected = Some(1);
        sheet.following = true;
    }

    pub(super) fn controls(self, sheet: &mut Sheet, ui: &Ui, r: Rect, source: &Spot) {
        let x = r.left();
        let y = r.top() + 365.;
        let title = "Bluff with the missed draw";
        heading(ui, pos2(x, y), title, 17., TEXT);
        let hint = "Each choice sets kings to bet every time, changes the draw’s bluff rate and shows the call with queens.";
        readout(
            ui,
            rect(x, y - 12., r.width(), 24.),
            "Try another rate",
            || format!("{title}. {hint}"),
        );
        let active = self.odds(sheet).filter(|o| o.kings == 1.).map(|o| o.draw);
        let at = rect(x, y + 20., r.width(), 37.);
        if let Some(rate) = rates(ui, at, active, sheet.job.is_none()) {
            Self { rate, ..self }.apply(sheet, ui, source);
        }
        paragraph(ui, r.with_min_y(at.bottom() + 14.), hint, MUTED);
    }
}
