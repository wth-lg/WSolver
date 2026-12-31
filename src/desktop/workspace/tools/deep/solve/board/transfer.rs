use super::*;
use wsolver::table::external::{Study as Preflop, board::BoardStudy};

pub(super) struct Export {
    input: Result<(BoardStudy, String), String>,
    copied: bool,
}

impl Export {
    pub(super) fn new(source: &Preflop, past: &[Study], study: &Study, hand: [Card; 2]) -> Self {
        let mut fits = Vec::new();
        let mut len = 0;
        for s in past.iter().chain([study]) {
            let n = s.fit.policy().board().cards().len();
            if n != len {
                fits.push(s.fit.as_ref());
                len = n;
            }
        }
        let input = BoardStudy::capture(source.clone(), &fits, study.prices.index, hand)
            .and_then(|data| data.to_json().map(|text| (data, text)));
        Self {
            input,
            copied: false,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect) -> bool {
        heading(ui, head.left_center(), "Board setup", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 165.),
            "Back to history",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let split = area.left() + area.width() * 0.56;
        let left = area.with_max_x(split - 6.);
        let control = area.with_min_x(split + 6.);
        panel(ui, left);
        panel(ui, control);
        let b = control.shrink(25.);
        let at = |y| b.min + vec2(0., y);
        let (study, text) = match &self.input {
            Ok(values) => values,
            Err(e) => {
                paragraph(ui, left.shrink(21.), e, CORAL);
                readout(ui, left, "setup error", || e.clone());
                return false;
            }
        };
        summary(ui, left.shrink(22.), study);
        heading(ui, at(12.), "Keep this decision", 19., TEXT);
        let note = "The text includes the full betting line, stack sizes, board, example hand and solve options. It leaves out other players’ cards and calculated prices.";
        paragraph(ui, b.with_min_y(at(52.).y), note, TEXT);
        let why = "Keep a copy in a note on your Mac. A fresh solve is required to recover prices.";
        paragraph(ui, b.with_min_y(at(175.).y), why, MUTED);
        if button(
            ui,
            b.with_min_y(b.bottom() - 45.),
            "Copy board setup",
            Some(MINT),
        ) {
            ui.ctx().copy_text(text.clone());
            self.copied = true;
        }
        let status = if self.copied {
            "Copied the full board setup.".into()
        } else {
            format!("{} bytes    ·    Plain text", text.len())
        };
        heading(ui, b.left_bottom() - vec2(0., 76.), &status, 16., MINT);
        readout(ui, b, "copy setup", || format!("{note} {why} {status}"));
        false
    }
}

pub(super) fn summary(ui: &Ui, b: Rect, data: &BoardStudy) {
    let at = |y| b.min + vec2(0., y);
    let title = format!(
        "{} seats   ·   {} preflop moves",
        data.preflop.game.stacks.len(),
        data.preflop.line.len() + 1
    );
    heading(ui, at(12.), &title, 18., TEXT);
    let w = ((b.width() - 40.) / 7. - 7.).min(70.);
    for (j, &c) in data.board.iter().chain(&data.example).enumerate() {
        let shift = if j >= data.board.len() { 30. } else { 0. };
        card(
            ui,
            rect(
                b.left() + j as f32 * (w + 8.) + shift,
                b.top() + 48.,
                w,
                w * 1.4,
            ),
            c,
        );
    }
    let y = w * 1.4 + 70.;
    let mut info = format!(
        "{title}. Board {}. Example {}.",
        card_names(&data.board),
        card_names(&data.example)
    );
    label(ui, at(y), "Board", 14., MUTED);
    label(
        ui,
        at(y) + vec2(data.board.len() as f32 * (w + 8.) + 30., 0.),
        "Example",
        14.,
        MUTED,
    );
    let h = ((b.height() - y - 36.) / 3.).min(92.);
    for (i, r) in data.rounds.iter().enumerate() {
        let name = ["Flop", "Turn", "River"][i];
        let row = rect(
            b.left(),
            b.top() + y + 30. + h * i as f32,
            b.width(),
            h - 7.,
        );
        ui.painter().rect_filled(row, 10, WELL);
        let place = row.left_center() + vec2(14., -12.);
        let method = method::name(r.config.rule);
        let moves = match r.moves.len() {
            0 => "First decision".into(),
            1 => "1 move".into(),
            m => format!("{m} moves"),
        };
        let workers = if r.config.threads == 1 {
            "worker"
        } else {
            "workers"
        };
        let meta = format!(
            "{} batches    ·    {} {workers}    ·    {} MiB",
            r.config.batches, r.config.threads, r.config.max_memory_mb
        );
        heading(ui, place, format!("{name}   ·   {method}"), 16., TEXT);
        right(ui, row.right_center() - vec2(14., 12.), &moves, 14., MINT);
        label(ui, place + vec2(0., 25.), &meta, 14., MUTED);
        info.push_str(&format!(" {name}. {method}. {moves}. {meta}."));
    }
    readout(ui, b, "export summary", || info.clone());
}
