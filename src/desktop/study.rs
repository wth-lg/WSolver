use super::{
    library::Lesson,
    model::{Decision, Hand, Study, class},
    paint::*,
};
use eframe::egui::*;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy)]
enum Mode {
    Study,
    Question,
    Answer(usize),
}

pub struct Session {
    pub study: Study,
    node: usize,
    lesson: Option<&'static Lesson>,
    selected: usize,
    mode: Mode,
}

impl Session {
    pub fn new(study: Study, lesson: Option<&'static Lesson>) -> Self {
        let node = lesson.map_or(0, |guide| guide.node);
        let selected = study.decisions[node].example();
        Self {
            study,
            node,
            lesson,
            selected,
            mode: Mode::Study,
        }
    }

    pub fn current(&self) -> &Decision {
        &self.study.decisions[self.node]
    }

    pub fn practicing(&self) -> bool {
        !matches!(self.mode, Mode::Study)
    }

    fn deal(&mut self) {
        let count = self.current().hands.len();
        if count > 1 {
            let tick = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos();
            self.selected = (self.selected + 1 + tick as usize % (count - 1)) % count;
        }
        self.mode = Mode::Question;
    }

    pub fn toggle(&mut self) {
        if self.practicing() {
            self.mode = Mode::Study;
        } else {
            self.deal();
        }
    }

    pub fn show(&mut self, ui: &Ui, main: Rect, gap: f32) {
        if self.practicing() {
            self.practice(ui, main);
            return;
        }
        let detail = main.with_min_x(main.right() - (main.width() * 0.35).clamp(286., 376.));
        let grid = main.with_max_x(detail.left() - gap);
        panel(ui, grid);
        panel(ui, detail);
        let r = grid.shrink(if gap < 15. { 13. } else { 18. });
        heading(
            ui,
            r.left_top() + vec2(0., 14.),
            "Range strategy",
            20.,
            TEXT,
        );
        let choices = &self.study.decisions;
        let width = (r.width() + 6.) / choices.len() as f32;
        for (i, node) in choices.iter().enumerate() {
            let tab = rect(r.left() + i as f32 * width, r.top() + 42., width - 6., 34.);
            if button(ui, tab, &node.title, (i == self.node).then_some(MINT)) {
                self.node = i;
                self.selected = node.example();
            }
        }
        let node = &choices[self.node];
        right(
            ui,
            r.right_top() + vec2(0., 14.),
            format!("{} to act", node.position),
            14.,
            MINT,
        );
        if node.hands.is_empty() {
            paragraph(
                ui,
                r.with_min_y(r.center().y),
                "No live combos reach this decision. Choose another line.",
                MUTED,
            );
            return;
        }
        let matrix = r.with_min_y(r.top() + 94.).with_max_y(r.bottom() - 78.);
        let selected = node.hands[self.selected].cell();
        if let Some(index) = hand_grid(ui, matrix, node, selected) {
            self.selected = index;
        }
        legend(ui, r.with_min_y(matrix.bottom() + 14.), node);
        details(
            ui,
            detail.shrink(18.),
            node,
            &mut self.selected,
            self.lesson.filter(|l| l.node == self.node),
        );
    }

    fn practice(&mut self, ui: &Ui, main: Rect) {
        panel(ui, main);
        let node = self.current();
        let hand = &node.hands[self.selected];
        let w = (main.width() - 100.).min(530.);
        let center = main.center().x;
        let top = main.center().y - 263.;
        let x = center - w / 2.;
        let p = ui.painter();
        let title = format!("{}   /   {} to act", node.title, node.position);
        p.text(
            pos2(center, top),
            Align2::CENTER_CENTER,
            title,
            bold(16.),
            MINT,
        );
        p.text(
            pos2(center, top + 41.),
            Align2::CENTER_CENTER,
            "What would you play?",
            bold(28.),
            TEXT,
        );
        let board = &self.study.board;
        let left = x + (5 - board.len()) as f32 * 31.;
        label(ui, pos2(left, top + 84.), "Board", 14., MUTED);
        for (i, c) in board.iter().enumerate() {
            card(ui, rect(left + i as f32 * 62., top + 108., 54., 76.), *c);
        }
        let divider = x + 348.;
        p.vline(divider, top + 81. ..=top + 190., Stroke::new(1., LINE));
        label(ui, pos2(x + w - 137., top + 84.), "Your hand", 14., MINT);
        for (i, c) in hand.cards.iter().enumerate() {
            card(
                ui,
                rect(x + w - 137. + i as f32 * 74., top + 102., 63., 88.),
                *c,
            );
        }
        match self.mode {
            Mode::Study => unreachable!(),
            Mode::Question => {
                let width = (w + 12.) / node.actions.len() as f32;
                let mut answer = None;
                for (i, a) in node.actions.iter().enumerate() {
                    let (name, col) = action(a, i);
                    if button(
                        ui,
                        rect(x + i as f32 * width, top + 235., width - 12., 50.),
                        &name,
                        Some(col),
                    ) {
                        answer = Some(i);
                    }
                }
                p.text(
                    pos2(center, top + 330.),
                    Align2::CENTER_CENTER,
                    "Pick an action to reveal its frequency and expected value in bb.",
                    FontId::proportional(15.),
                    MUTED,
                );
                if let Some(i) = answer {
                    self.mode = Mode::Answer(i);
                }
            }
            Mode::Answer(i) => {
                let (name, color) = action(&node.actions[i], i);
                heading(
                    ui,
                    pos2(x, top + 224.),
                    format!("You chose {name}"),
                    18.,
                    color,
                );
                let loss = hand.loss(i);
                right(
                    ui,
                    pos2(x + w, top + 224.),
                    format!("EV loss  {loss:.3} bb"),
                    18.,
                    TEXT,
                );
                action_table(ui, rect(x, top + 256., w, 160.), node, hand);
                let best = ev_text(hand.best_ev());
                let note = format!(
                    "This strategy plays your action {:.1}% of the time. The best EV is {best} bb. EV loss measures how much your choice gives up on average.",
                    hand.frequency[i] * 100.
                );
                paragraph(ui, rect(x, top + 410., w, 52.), note, MUTED);
                if button(
                    ui,
                    rect(x, top + 483., w, 44.),
                    if node.hands.len() > 1 {
                        "Next hand"
                    } else {
                        "Retry hand"
                    },
                    Some(MINT),
                ) {
                    self.deal();
                }
            }
        }
    }
}

fn hand_grid(ui: &Ui, r: Rect, node: &Decision, selected: usize) -> Option<usize> {
    let p = ui.painter();
    let step = (r.size() + Vec2::splat(3.)) / 13.;
    let font = bold((step.x * 0.36).clamp(11., 15.));
    let mut picked = None;
    for (i, cell) in node.cells.iter().enumerate() {
        let min = r.min + vec2((i % 13) as f32 * step.x, (i / 13) as f32 * step.y);
        let tile = Rect::from_min_size(min, step - Vec2::splat(3.));
        let text = class(i);
        let fg = if cell.indices.is_empty() {
            p.rect_filled(tile, 4, rgb(34, 43, 57));
            rgb(124, 141, 163)
        } else {
            let mut x = tile.left();
            for (j, share) in cell.mix.iter().enumerate() {
                let end = x + tile.width() * share;
                if end > x {
                    let clip = tile.with_min_x(x).with_max_x(end);
                    p.with_clip_rect(clip)
                        .rect_filled(tile, 4, action(&node.actions[j], j).1);
                }
                x = end;
            }
            let response = hit(ui, tile, ("cell", i));
            if response.clicked() {
                picked = Some(cell.indices[0]);
            }
            if i == selected || response.hovered() || response.has_focus() {
                let line = if i == selected { 2. } else { 1. };
                p.rect_stroke(
                    tile.expand(1.),
                    5,
                    Stroke::new(line, TEXT),
                    StrokeKind::Inside,
                );
                outline(ui, tile.shrink(1.), 3, INK);
            }
            response.on_hover_ui(|ui| {
                ui.strong(format!("{text}   ·   {} live combos", cell.indices.len()));
                for (j, f) in cell.mix.iter().enumerate() {
                    let (name, col) = action(&node.actions[j], j);
                    ui.colored_label(col, format!("{name}    {:.1}%", 100. * f));
                }
            });
            INK
        };
        p.text(tile.center(), Align2::CENTER_CENTER, text, font.clone(), fg);
    }
    picked
}

fn legend(ui: &Ui, r: Rect, node: &Decision) {
    let w = r.width() / node.mix.len() as f32;
    for (i, f) in node.mix.iter().enumerate() {
        let (name, col) = action(&node.actions[i], i);
        let x = r.left() + w * i as f32;
        let y = r.top() + 12.;
        ui.painter().rect_filled(rect(x, y - 5., 10., 10.), 3, col);
        heading(
            ui,
            pos2(x + 16., y),
            format!("{name}  {:.1}%", f * 100.),
            if w < 144. { 12. } else { 14. },
            TEXT,
        );
    }
    label(
        ui,
        r.left_bottom() - vec2(0., 12.),
        "s = suited    o = offsuit",
        13.,
        MUTED,
    );
    right(
        ui,
        r.right_bottom() - vec2(0., 12.),
        format!("{} live combos", node.hands.len()),
        13.,
        MUTED,
    );
}

fn details(ui: &Ui, r: Rect, node: &Decision, selected: &mut usize, lesson: Option<&Lesson>) {
    let x = r.left();
    let y = r.top();
    let cell = node.hands[*selected].cell();
    let group = &node.cells[cell].indices;
    let compact = r.height() < 640.;
    let top = y + if compact { 134. } else { 158. };
    let width = (r.width() + 6.) / 3.;
    let row = if compact { 31. } else { 36. };
    for (i, index) in group.iter().enumerate() {
        let cr = rect(
            x + (i % 3) as f32 * width,
            top + (i / 3) as f32 * row,
            width - 6.,
            row - 5.,
        );
        let response = hit(ui, cr, ("combo", index));
        if response.clicked() {
            *selected = *index;
        }
        let active = *selected == *index;
        ui.painter()
            .rect_filled(cr, 6, if active { rgb(26, 65, 68) } else { WELL });
        outline(
            ui,
            cr,
            6,
            if active {
                MINT
            } else if response.hovered() {
                MUTED
            } else {
                LINE
            },
        );
        combo(ui, cr, node.hands[*index].cards);
    }
    let hand = &node.hands[*selected];
    heading(ui, pos2(x, y + 14.), "Hand detail", 20., TEXT);
    right(
        ui,
        pos2(r.right(), y + 14.),
        format!("{} live", group.len()),
        14.,
        MUTED,
    );
    let h = if compact { 70. } else { 90. };
    let w = h * 0.71;
    for (i, c) in hand.cards.iter().enumerate() {
        card(ui, rect(x + i as f32 * (w + 8.), y + 47., w, h), *c);
    }
    let meta = x + 2. * w + 26.;
    heading(ui, pos2(meta, y + 47. + h * 0.34), class(cell), 28., TEXT);
    label(
        ui,
        pos2(meta, y + 47. + h * 0.72),
        format!("Weight  {:.0}%", 100. * hand.weight),
        13.,
        MUTED,
    );
    let table_top = top + group.len().div_ceil(3) as f32 * row + 20.;
    action_table(ui, rect(x, table_top, r.width(), 162.), node, hand);
    let note = r.with_min_y(r.bottom() - if compact { 106. } else { 128. });
    ui.painter().rect_filled(note, 10, WELL);
    heading(
        ui,
        note.left_top() + vec2(13., 20.),
        lesson.map_or("Try a decision", |l| l.title),
        14.,
        MINT,
    );
    paragraph(
        ui,
        note.shrink(13.).with_min_y(note.top() + 38.),
        lesson.map_or("Pick a colored hand and compare actions. EV is the average payoff in big blinds. Try it in Practice.", |l| l.focus),
        MUTED,
    );
}

fn ev_text(ev: f32) -> String {
    let rounded = format!("{ev:.3}");
    if rounded == "-0.000" {
        "0.000".into()
    } else {
        rounded
    }
}

fn action_table(ui: &Ui, r: Rect, node: &Decision, hand: &Hand) {
    let x = r.left();
    let y = r.top();
    let freq = x + r.width() * 0.64;
    label(ui, pos2(x, y + 9.), "Action", 13., MUTED);
    right(ui, pos2(freq, y + 9.), "Frequency", 13., MUTED);
    right(ui, pos2(r.right(), y + 9.), "EV (bb)", 13., MUTED);
    for (i, a) in node.actions.iter().enumerate() {
        let (name, col) = action(a, i);
        let mid = y + 40. + i as f32 * 43.;
        let f = hand.frequency[i];
        heading(ui, pos2(x, mid), name, 14., col);
        right(ui, pos2(freq, mid), format!("{:.1}%", f * 100.), 15., TEXT);
        right(ui, pos2(r.right(), mid), ev_text(hand.ev[i]), 15., TEXT);
        let track = rect(x, mid + 14., r.width(), 4.);
        ui.painter().rect_filled(track, 2, LINE);
        ui.painter()
            .rect_filled(track.with_max_x(x + track.width() * f), 2, col);
    }
}
