//! Read a completed preflop round without editing its decisions.
mod solve;
use super::{FULL, Line, Profile, SHORT, Screen, bb};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::sampled::six::flop::Flop;

const BOARDS: [(&str, [u8; 3]); 3] = [
    ("Three suits", [43, 26, 4]),
    ("One suit", [39, 35, 31]),
    ("Paired", [50, 49, 19]),
];

#[derive(Default)]
pub(super) struct Panel {
    preset: usize,
    guess: Option<usize>,
    run: Screen<solve::ResultView>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.run.stop();
    }
}

impl Panel {
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        p: &Profile,
        line: &Line,
    ) -> bool {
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
            if view.show(ui, row, left, side, BOARDS[self.preset].1) {
                self.run = Screen::First;
                ui.ctx().request_discard("Edit flop setup");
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
        for (i, (title, _)) in BOARDS.iter().enumerate() {
            let r = rect(
                row.left() + 131. + 117. * i as f32,
                row.top(),
                110.,
                row.height(),
            );
            if button(ui, r, title, (self.preset == i).then_some(BLUE)) {
                self.preset = i;
                self.run = Screen::First;
                ui.ctx().request_discard("Change the flop");
            }
        }
        let board = BOARDS[self.preset].1;
        match p.flop(line, board) {
            Err(message) => {
                let area = left.union(side);
                panel(ui, area);
                paragraph(ui, area.shrink(24.), message, CORAL);
                readout(ui, area, "flop unavailable", || message.into());
            }
            Ok(start) => {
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
        let title = "Who acts first?";
        let clue = "Start just left of the dealer button. Go clockwise and skip anyone who folded.";
        heading(ui, at(16.), title, 25., TEXT);
        paragraph(ui, b.with_min_y(at(44.).y), clue, MUTED);
        readout(ui, b.with_max_y(at(93.).y), "flop question", || {
            format!("{title} {clue}")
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
        let (note, ink) = match &self.run {
            Screen::Error(error) => (error.as_str(), CORAL),
            _ => (
                "Keep all six ranges. Check or bet half the pot, with no raises or later bets. Try king–queen for the first player.",
                MUTED,
            ),
        };
        paragraph(ui, info, note, ink);
        readout(ui, info, "flop limits", || note.into());
        if button(
            ui,
            b.with_min_y(b.bottom() - 44.),
            "Solve this flop",
            Some(MINT),
        ) {
            let start = f.clone();
            self.run = Screen::launch(move |cancel| solve::train(start, cancel));
            ui.ctx().request_discard("Train on this flop");
        }
    }
}

fn ledger(ui: &Ui, r: Rect, f: &Flop, board: [u8; 3]) {
    panel(ui, r);
    let b = r.shrink(19.);
    let p = ui.painter();
    let hero = b.with_max_y(b.top() + (b.height() * 0.32).clamp(117., 176.));
    p.rect_filled(hero, 14, rgb(20, 66, 66));
    let h = (hero.height() - 32.).min(106.);
    let w = h * 0.70;
    let x = hero.left() + 18.;
    for (i, c) in board.into_iter().enumerate() {
        card(
            ui,
            rect(x + i as f32 * (w + 6.), hero.center().y - h * 0.5, w, h),
            c,
        );
    }
    let pot = format!("{} bb", bb(f.pot() as u32));
    let center = pos2((x + 3. * (w + 6.) + hero.right()) * 0.5, hero.center().y);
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
    let players = f.live_mask().count_ones();
    let mut spoken = format!("Flop {}. Pot {pot}. {players} players.", card_names(&board));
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
        let live = f.live_mask() & (1 << s) != 0;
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
        let paid = bb(f.committed()[s]);
        let left = bb(f.remaining()[s]);
        right(ui, column(0.71, y), format!("{paid} bb"), 14., color);
        right(ui, column(0.975, y), format!("{left} bb"), 14., color);
        spoken.push_str(&format!(" {name} {tag}. Paid {paid} bb, {left} bb left."));
    }
    readout(ui, b, "flop pot", || spoken.clone());
}
