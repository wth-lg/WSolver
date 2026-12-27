mod lock;
mod path;
mod practice;
use super::{
    library::Lesson,
    model::{Decision, Hand, Study, chips, class},
    paint::*,
};
use eframe::egui::*;
use practice::Practice;

pub struct Session {
    pub study: Study,
    node: usize,
    lesson: Option<&'static Lesson>,
    selected: usize,
    practice: Practice,
    experiment: lock::Lab,
}

impl Session {
    pub fn new(study: Study, lesson: Option<&'static Lesson>) -> Self {
        let node = study.entry;
        let selected = study.decisions[node].example();
        Self {
            study,
            node,
            lesson,
            selected,
            practice: Practice::default(),
            experiment: lock::Lab::default(),
        }
    }

    pub fn line(&self) -> &[String] {
        &self.study.solved.tree().decisions()[self.node].line
    }

    pub fn current(&self) -> &Decision {
        &self.study.decisions[self.node]
    }

    pub fn practicing(&self) -> bool {
        self.practice.active()
    }

    pub fn toggle(&mut self) {
        self.practice.toggle(&self.study.decisions[self.node]);
    }

    pub fn show(&mut self, ui: &Ui, main: Rect, gap: f32) {
        if self.practicing() {
            self.practice.show(ui, main, &self.study, self.node);
            return;
        }
        let detail = main.with_min_x(main.right() - (main.width() * 0.35).clamp(286., 376.));
        let grid = main.with_max_x(detail.left() - gap);
        panel(ui, grid);
        panel(ui, detail);
        let r = grid.shrink(if gap < 15. { 13. } else { 18. });
        if let Some(index) = path::show(ui, r, self) {
            self.node = index;
            self.selected = self.current().example();
            ui.ctx().request_discard("Changed decision");
            return;
        }
        let node = &self.study.decisions[self.node];
        if node.hands.is_empty() {
            paragraph(
                ui,
                r.with_min_y(r.center().y),
                "No live combos reach this decision. Choose an earlier step.",
                MUTED,
            );
            return;
        }
        let matrix = r.with_min_y(r.top() + 126.).with_max_y(r.bottom() - 68.);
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
            self.lesson.filter(|_| self.node == self.study.entry),
        );
        self.experiment.show(
            ui,
            detail.shrink(18.),
            &self.study,
            self.node,
            self.selected,
        );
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

fn fit(ui: &Ui, name: &str, size: f32, width: f32) -> FontId {
    let measured = ui
        .painter()
        .layout_no_wrap(name.into(), bold(size), TEXT)
        .size()
        .x;
    bold(size * (width / measured).min(1.))
}

fn reach(weight: f32) -> String {
    if weight > 0. && weight < 0.001 {
        "<0.1%".into()
    } else {
        format!("{:.1}%", weight * 100.)
    }
}

fn legend(ui: &Ui, r: Rect, node: &Decision) {
    let w = r.width() / node.mix.len() as f32;
    for (i, f) in node.mix.iter().enumerate() {
        let (name, col) = action(&node.actions[i], i);
        let x = r.left() + w * i as f32;
        let y = r.top() + 12.;
        ui.painter().rect_filled(rect(x, y - 5., 10., 10.), 3, col);
        let text = format!("{name}  {:.1}%", f * 100.);
        ui.painter().text(
            pos2(x + 16., y),
            Align2::LEFT_CENTER,
            &text,
            fit(ui, &text, if w < 144. { 12. } else { 14. }, w - 20.),
            TEXT,
        );
    }
    label(
        ui,
        r.left_bottom() - vec2(0., 12.),
        "s = suited   o = offsuit",
        13.,
        MUTED,
    );
    ui.painter().text(
        r.center_bottom() + vec2(12., -12.),
        Align2::CENTER_CENTER,
        format!("Opp. reach  {}", reach(node.opponent_reach)),
        FontId::proportional(13.),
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
    let h = if compact { 70. } else { 90. };
    right(
        ui,
        pos2(r.right(), y + 47. + h * 0.34),
        format!("{} live", group.len()),
        14.,
        MUTED,
    );
    let w = h * 0.71;
    for (i, c) in hand.cards.iter().enumerate() {
        card(ui, rect(x + i as f32 * (w + 8.), y + 47., w, h), *c);
    }
    let meta = x + 2. * w + 26.;
    heading(ui, pos2(meta, y + 47. + h * 0.34), class(cell), 28., TEXT);
    label(
        ui,
        pos2(meta, y + 47. + h * 0.72),
        format!("Reach  {}", reach(hand.weight)),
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
        lesson.map_or("Pick a hand, then try Practice. A mix is harder to predict. EV is the average payoff in bb.", |l| l.focus),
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
        ui.painter().text(
            pos2(x, mid),
            Align2::LEFT_CENTER,
            &name,
            fit(ui, &name, 14., freq - x - 66.),
            col,
        );
        right(ui, pos2(freq, mid), format!("{:.1}%", f * 100.), 15., TEXT);
        right(ui, pos2(r.right(), mid), ev_text(hand.ev[i]), 15., TEXT);
        let track = rect(x, mid + 14., r.width(), 4.);
        ui.painter().rect_filled(track, 2, LINE);
        ui.painter()
            .rect_filled(track.with_max_x(x + track.width() * f), 2, col);
    }
}
