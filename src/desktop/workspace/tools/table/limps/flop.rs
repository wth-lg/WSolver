//! Read a completed preflop round without editing its decisions.
mod play;
mod settings;
pub(super) mod shelf;
mod solve;
use super::super::late::{CardDraft, CardEdit};
use super::{FULL, Line, Profile, SHORT, Screen, bb};
use crate::desktop::paint::*;
use eframe::egui::*;
use solve::Launch;
use wsolver::table::sampled::six::flop::Flop;

const BOARDS: [(&str, [u8; 3]); 3] = [
    ("Three suits", [43, 26, 4]),
    ("One suit", [39, 35, 31]),
    ("Paired", [50, 49, 19]),
];

#[derive(Default)]
pub(super) struct Panel {
    cards: Option<[u8; 5]>,
    edit: Option<CardDraft>,
    guess: Option<usize>,
    setup: settings::Setup,
    settings: Option<settings::Draft>,
    run: Screen<solve::ResultView>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.run.stop();
    }
}

impl Panel {
    /// Separate shortcut. Keep the learner’s current squeeze study intact.
    pub(super) fn practice(profile: &Profile, line: &Line, lesson: super::super::Lesson) -> Self {
        use super::super::Lesson;
        let mut panel = Self::default();
        let [h, k, a, b, c] = panel.selected();
        let mode = match lesson {
            Lesson::Flop => Launch::Play { through: false },
            Lesson::Through => Launch::Play { through: true },
            Lesson::Call => Launch::Call,
            Lesson::Joint => Launch::Joint([a, b, c]),
        };
        let setup = panel.setup;
        panel.run = match profile.flop(line, [a, b, c]) {
            Ok(start) => Screen::launch(move |stop| solve::train(start, [h, k], setup, mode, stop)),
            Err(message) => Screen::Error(message.into()),
        };
        panel
    }
    fn selected(&self) -> [u8; 5] {
        let [a, b, c] = BOARDS[0].1;
        self.cards.unwrap_or([44, 41, a, b, c])
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        p: &Profile,
        line: &Line,
    ) -> bool {
        if let Some(edit) = &mut self.edit {
            if let Some(change) = edit.show(ui, row, left.union(side), "Use cards", |ui, r| {
                let title = "Hand for the first player on the flop";
                heading(ui, r.left_center(), title, 17., TEXT);
                readout(ui, r, "hand owner", || title.into());
            }) {
                if let CardEdit::Start(cards) = change {
                    self.cards = Some(cards);
                    self.run = Screen::First;
                }
                self.edit = None;
                ui.ctx().request_discard("Return from card selection");
            }
            return false;
        }
        let [h, k, a, b, c] = self.selected();
        let board = [a, b, c];
        if self.run.running(
            ui,
            row,
            left.union(side),
            "Solving the flop…",
            "Training exact hands and checking the two moves on fresh deals",
        ) {
            return false;
        }
        if let Screen::Ready(view) = &mut self.run {
            if view.show(ui, row, left, side, board) {
                self.setup.rule = view.rule();
                let [h, k] = view.hand;
                self.cards = Some([h, k, a, b, c]);
                self.run = Screen::First;
                ui.ctx().request_discard("Edit flop setup");
            }
            return false;
        }
        if let Some(draft) = &mut self.settings {
            if draft.show(ui, row, left, side, &mut self.setup) {
                self.settings = None;
                self.run = Screen::First;
                ui.ctx().request_discard("Close flop settings");
            }
            return false;
        }
        if button(
            ui,
            row.with_min_x(row.right() - 144.),
            "Back to preflop",
            None,
        ) {
            return true;
        }
        heading(ui, row.left_center(), "On the flop", 19., TEXT);
        for (i, (title, preset)) in BOARDS.iter().enumerate() {
            let r = rect(
                row.left() + 131. + 117. * i as f32,
                row.top(),
                110.,
                row.height(),
            );
            if button(ui, r, title, (board == *preset).then_some(BLUE)) {
                if preset.contains(&h) || preset.contains(&k) {
                    self.run = Screen::Error(
                        "That board includes a card in your hand. Choose Change cards to swap it."
                            .into(),
                    );
                } else {
                    self.cards = Some([h, k, preset[0], preset[1], preset[2]]);
                    self.run = Screen::First;
                }
                ui.ctx().request_discard("Change the flop");
            }
        }
        if button(
            ui,
            rect(row.left() + 482., row.top(), 126., row.height()),
            "Change cards",
            None,
        ) {
            self.edit = Some(CardDraft::new(self.selected()));
            ui.ctx().request_discard("Edit flop hand and board");
            return false;
        }
        match p.flop(line, board) {
            Err(message) => {
                let area = left.union(side);
                panel(ui, area);
                paragraph(ui, area.shrink(24.), message, CORAL);
                readout(ui, area, "flop unavailable", || message.into());
            }
            Ok(start) => {
                if button(
                    ui,
                    rect(row.left() + 616., row.top(), 126., row.height()),
                    "Flop settings",
                    Some(BLUE),
                ) {
                    self.settings = Some(settings::Draft::new(self.setup, &start));
                    ui.ctx().request_discard("Choose a bet and training method");
                    return false;
                }
                ledger(ui, left, &start, board);
                self.order(ui, side, &start);
            }
        }
        false
    }

    fn order(&mut self, ui: &Ui, r: Rect, f: &Flop) {
        panel(ui, r);
        let b = r.shrink(20.);
        let at = |y| b.min + vec2(0., y);
        let [h, k, ..] = self.selected();
        for (i, c) in [h, k].into_iter().enumerate() {
            card(
                ui,
                rect(b.right() - 69. + i as f32 * 37., b.top() - 4., 32., 43.),
                c,
            );
        }
        let title = "Who acts first?";
        let clue = "Start just left of the dealer button. Go clockwise and skip anyone who folded.";
        heading(ui, at(16.), title, 25., TEXT);
        paragraph(ui, b.with_min_y(at(44.).y), clue, MUTED);
        readout(ui, b.with_max_y(at(93.).y), "flop question", || {
            format!("{title} {clue} Example hand, {}.", card_names(&[h, k]))
        });
        let w = (b.width() - 8.) * 0.5;
        let mut low = 0.;
        let first = f.first();
        let active = (0..6).filter(|&s| f.live_mask() & (1 << s) != 0);
        for (index, s) in active.enumerate() {
            let tile = rect(
                b.left() + (index % 2) as f32 * (w + 8.),
                at(103. + 49. * (index / 2) as f32).y,
                w,
                41.,
            );
            low = tile.bottom();
            let highlight = (self.guess == Some(s)).then_some(if s == first { MINT } else { GOLD });
            if button(ui, tile, FULL[s], highlight) {
                self.guess = Some(s);
                ui.ctx().request_discard("Explain the order");
            }
        }
        let (answer, ink) = match self.guess {
            None => (
                "Choose a seat. Players can check for free until someone bets.".to_owned(),
                MUTED,
            ),
            Some(s) if s == first => (
                format!(
                    "Correct. {} acts first with {} bb left. A check costs nothing.",
                    FULL[s],
                    bb(f.remaining()[s])
                ),
                MINT,
            ),
            Some(_) => (
                format!(
                    "{} acts first. The order starts at the small blind, even if someone else raised preflop.",
                    FULL[first]
                ),
                GOLD,
            ),
        };
        let hint = b.with_min_y(low + 18.).with_max_y(low + 96.);
        paragraph(ui, hint, &answer, ink);
        readout(ui, hint, "first player", || answer.clone());
        let info = b.with_min_y(b.bottom() - 116.).with_max_y(b.bottom() - 52.);
        let wager = self.setup.bet(f);
        let note = format!(
            "{}   ·   Check or bet {} bb. The first player holds the cards above. Play to river adds half-pot bets on later streets. No raises.",
            super::methods::name(self.setup.rule),
            bb(wager)
        );
        let (note, ink) = match &self.run {
            Screen::Error(error) => (error.as_str(), CORAL),
            _ => (note.as_str(), MUTED),
        };
        paragraph(ui, info, note, ink);
        readout(ui, info, "flop limits", || note.into());
        let buttons = b.with_min_y(b.bottom() - 44.);
        let width = (buttons.width() - 12.) / 3.;
        let slot = |i: usize| {
            rect(
                buttons.left() + i as f32 * (width + 6.),
                buttons.top(),
                width,
                buttons.height(),
            )
        };
        let mode = if button(ui, slot(0), "Play this flop", None) {
            Launch::Play { through: false }
        } else if button(ui, slot(1), "Play to river", Some(BLUE)) {
            Launch::Play { through: true }
        } else if button(ui, slot(2), "Solve this flop", Some(MINT)) {
            Launch::Solve
        } else {
            return;
        };
        let start = f.clone();
        let setup = self.setup;
        self.run = Screen::launch(move |cancel| solve::train(start, [h, k], setup, mode, cancel));
        ui.ctx().request_discard("Train on this flop");
    }
}

fn ledger(ui: &Ui, r: Rect, f: &Flop, board: [u8; 3]) {
    contributions(ui, r, f, board, f.committed(), f.live_mask());
}

fn contributions(ui: &Ui, r: Rect, f: &Flop, board: [u8; 3], paid_in: &[u32], still_in: u16) {
    panel(ui, r);
    let b = r.shrink(19.);
    let p = ui.painter();
    let hero = b.with_max_y(b.top() + (b.height() * 0.32).clamp(117., 176.));
    p.rect_filled(hero, 14, rgb(20, 66, 66));
    let board = [&board[..], &f.community()[3..]].concat();
    let h = (hero.height() - 32.)
        .min(106.)
        .min(((hero.width() - 148.) / board.len() as f32 - 6.) / 0.70);
    let w = h * 0.70;
    let x = hero.left() + 18.;
    for (i, &c) in board.iter().enumerate() {
        card(
            ui,
            rect(x + i as f32 * (w + 6.), hero.center().y - h * 0.5, w, h),
            c,
        );
    }
    let pot = format!("{} bb", bb(paid_in.iter().sum()));
    let center = pos2(
        (x + board.len() as f32 * (w + 6.) + hero.right()) * 0.5,
        hero.center().y,
    );
    p.text(
        center - vec2(0., 19.),
        Align2::CENTER_CENTER,
        "POT",
        bold(12.),
        MINT,
    );
    p.text(
        center + vec2(0., 7.),
        Align2::CENTER_CENTER,
        &pot,
        bold(26.),
        TEXT,
    );
    let players = still_in.count_ones();
    let mut spoken = format!(
        "{:?} {}. Pot {pot}. {players} players.",
        f.street(),
        card_names(&board)
    );
    let label_y = hero.bottom() + 26.;
    let column = |fraction: f32, y: f32| pos2(b.left() + b.width() * fraction, y);
    heading(
        ui,
        column(0.02, label_y),
        format!("{players} still in"),
        16.,
        TEXT,
    );
    right(ui, column(0.71, label_y), "Paid in", 14., MUTED);
    right(ui, column(0.975, label_y), "Stack left", 14., MUTED);
    let pitch = ((b.bottom() - label_y - 20.) / 6.).min(69.);
    for (s, name) in FULL.iter().enumerate() {
        let live = still_in & (1 << s) != 0;
        let y = label_y + 20. + (s as f32 + 0.5) * pitch;
        let tile = rect(b.left(), y - pitch / 2. + 2., b.width(), pitch - 4.);
        if live {
            p.rect_filled(tile, 8, rgb(31, 51, 60));
        }
        let color = if live { TEXT } else { MUTED };
        let tag = if live { SHORT[s] } else { "Fold" };
        heading(
            ui,
            column(0.025, y),
            tag,
            14.,
            if live { MINT } else { MUTED },
        );
        label(ui, column(0.15, y), name, 14., color);
        let paid = bb(paid_in[s]);
        let left = bb(f.game().stacks[s] - paid_in[s]);
        right(ui, column(0.71, y), format!("{paid} bb"), 14., color);
        right(ui, column(0.975, y), format!("{left} bb"), 14., color);
        spoken.push_str(&format!(" {name} {tag}. Paid {paid} bb, {left} bb left."));
    }
    readout(ui, b, "flop pot", || spoken.clone());
}
