mod breakdown;
mod chooser;
mod compare;
mod deal;
mod ev_map;
mod explain;
mod grid;
mod lock;
mod path;
mod practice;
pub(super) mod space;
mod table;
mod tree;
use super::{
    library::Lesson,
    model::{Decision, Hand, Study, chips, class, display_chips},
    paint::{study_action as action, *},
};
use chop_solver::cards::Card;
use eframe::egui::*;
use grid::hand_grid;
use practice::Practice;

/// Initial display only. Never part of the solver input or a saved spot.
#[derive(Clone, Copy)]
pub(super) enum Focus {
    Lesson(&'static Lesson),
    Review {
        player: usize,
        cards: [Card; 2],
    },
    Decision {
        card: Card,
        player: usize,
        hand: Option<[Card; 2]>,
    },
}

pub struct Session {
    pub study: Study,
    node: usize,
    tree: Option<tree::Browser>,
    lesson: Option<&'static Lesson>,
    selected: usize,
    chooser: chooser::Chooser,
    show_table: bool,
    pub(super) setup_open: Option<bool>,
    practice: Practice,
    experiment: lock::Lab,
    explanation: Option<explain::Explanation>,
    picker: Option<deal::Picker>,
    ev_map: Option<ev_map::Map>,
    breakdown: Option<breakdown::Breakdown>,
    comparison: Option<Result<compare::Comparison, String>>,
}

impl Session {
    pub fn new(study: Study, lesson: Option<&'static Lesson>) -> Self {
        let node = study.entry;
        let selected = study.decisions[node].example();
        Self {
            study,
            node,
            tree: None,
            lesson,
            chooser: Default::default(),
            show_table: lesson.is_some(),
            setup_open: None,
            selected,
            practice: Practice::default(),
            experiment: lock::Lab::default(),
            explanation: None,
            picker: None,
            ev_map: None,
            breakdown: None,
            comparison: None,
        }
    }

    pub(super) fn from_solve(
        study: Study,
        focus: Option<Focus>,
        line: &[String],
    ) -> Result<Self, String> {
        let entry = &study.solved.tree().decisions()[study.entry];
        let matches = |player| entry.player == player && entry.line == line;
        let hands = &study.decisions[study.entry].hands;
        let ([a, b], missing) = match focus {
            None => return Ok(Self::new(study, None)),
            Some(Focus::Lesson(lesson)) => return Ok(Self::new(study, Some(lesson))),
            Some(Focus::Review { player, cards }) => {
                if !matches(player) {
                    return Err("Study could not match the decision from Review.".into());
                }
                (
                    cards,
                    "Your cards have no live result here. Choose Solve spot to explore the range.",
                )
            }
            Some(Focus::Decision { card, player, hand }) => {
                if study.board.last() != Some(&card) || !matches(player) {
                    return Err("Study could not match the reported card, line and seat.".into());
                }
                let Some(cards) = hand else {
                    if hands.is_empty() {
                        return Err("No live hands have values at the reported decision.".into());
                    }
                    return Ok(Self::new(study, None));
                };
                (
                    cards,
                    "The reported hand has no live values at this decision.",
                )
            }
        };
        let selected = hands
            .iter()
            .position(|h| h.cards == [a, b] || h.cards == [b, a])
            .ok_or(missing)?;
        Ok(Self {
            selected,
            ..Self::new(study, None)
        })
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
        self.chooser = Default::default();
        self.tree = None;
        self.ev_map = None;
        self.breakdown = None;
        self.comparison = None;
        self.explanation = None;
        self.practice.toggle(&self.study.decisions[self.node]);
    }

    pub fn show(&mut self, ui: &mut Ui, main: Rect, gap: f32, reporting: bool) {
        if self.practicing() {
            self.practice.show(ui, main, &self.study, self.node);
            return;
        }
        let focused = self.focused(ui);
        let (grid, detail) = space::panes(main, gap, focused);
        if !focused {
            panel(ui, grid);
        }
        panel(ui, detail);
        let r = space::inner(grid, gap, focused);
        if let Some(index) = self
            .browse_tree(ui, r, reporting)
            .or_else(|| path::show(ui, r, self))
        {
            self.ev_map = None;
            self.breakdown = None;
            self.comparison = None;
            self.explanation = None;
            self.chooser = Default::default();
            self.node = index;
            self.selected = self.current().example();
            ui.ctx().request_discard("Changed decision");
            return;
        }
        self.compare(ui, r);
        let node = &self.study.decisions[self.node];
        if node.hands.is_empty() {
            if focused {
                space::board(ui, r.with_min_y(r.top() + 122.), &self.study.board);
            }
            paragraph(
                ui,
                r.with_min_y(r.center().y),
                if node.line_probability == 0. {
                    "No live combos reach this decision. Choose an earlier step."
                } else {
                    "No action EVs are available here. Check the range weights or choose an earlier step."
                },
                MUTED,
            );
            return;
        }
        let (top, bottom) = if focused {
            (112., 68.)
        } else if node.actions.len() > 3 {
            (176., 92.)
        } else {
            (126., 68.)
        };
        let matrix = r.with_min_y(r.top() + top).with_max_y(r.bottom() - bottom);
        let before = self.selected;
        if !reporting
            && node.actions.len() > 1
            && button(
                ui,
                rect(matrix.left() + 140., matrix.top(), 72., 32.),
                "EV map",
                None,
            )
        {
            self.ev_map = Some(ev_map::Map::new(self.selected));
        }
        let hands = &self.chooser.controls(ui);
        table::controls(
            hands,
            matrix,
            &mut self.show_table,
            &mut self.selected,
            node.hands.len(),
            focused.then_some(&self.study.board),
        );
        let body = matrix.with_min_y(matrix.top() + 42.);
        if !self.show_table
            && let Some(index) = hand_grid(hands, body, node, node.hands[self.selected].cell())
        {
            self.selected = index;
        }
        legend(
            ui,
            r.with_min_y(matrix.bottom() + if focused { 3. } else { 14. }),
            node,
            focused,
        );
        if reporting {
            heading(
                ui,
                detail.left_top() + vec2(18., 32.),
                "Hand detail",
                20.,
                TEXT,
            );
        } else {
            self.chooser
                .show(hands, detail.shrink(18.), node, &mut self.selected);
        }
        let (note, space) = details(
            hands,
            detail.shrink(18.),
            node,
            &mut self.selected,
            self.lesson.filter(|_| self.node == self.study.entry),
        );
        if before != self.selected {
            ui.ctx().request_discard("Update hand selection");
        }
        if self.show_table {
            table::draw(ui, body, self);
        } else {
            table::hand_readout(hands, detail, self);
        }
        if reporting {
            if self.picker.is_none() {
                right(
                    ui,
                    detail.right_top() + vec2(-18., 32.),
                    "Stopping…",
                    13.,
                    MUTED,
                );
            }
            return;
        }
        self.show_ev_map(ui);
        self.explain(ui, note);
        self.hand_groups(ui, r, space);
        self.experiment.show(
            ui,
            detail.shrink(18.),
            &self.study,
            self.node,
            self.selected,
        );
    }
}

fn fit(ui: &Ui, name: &str, size: f32, width: f32) -> FontId {
    let measured = ui
        .painter()
        .layout_no_wrap(name.into(), bold(size), TEXT)
        .size()
        .x;
    bold(size * (width / measured).min(1.))
}

fn line_reach(p: f64) -> String {
    let pct = p * 100.;
    let chance = if p == 0. || p == 1. {
        format!("{pct:.0}%")
    } else if p > 0.99999 {
        ">99.999%".into()
    } else if p < 1e-9 {
        format!("{pct:.2e}%")
    } else if p < 0.001 {
        let deals = 1. / p;
        let odds = if deals >= 1e6 {
            format!("{:.2} million", deals / 1e6)
        } else {
            format!("{deals:.0}")
        };
        let digits = (-p.log10()).ceil() as usize;
        format!("{pct:.digits$}%  (about 1 in {odds})")
    } else {
        format!("{pct:.3}%")
    };
    format!("Line reach from street start   {chance}")
}

fn gap_note(locked: bool) -> &'static str {
    if locked {
        "Locks limit play. The game-wide gap counts only allowed changes."
    } else {
        "The target covers the whole game. Rare lines can have large EV gaps."
    }
}

fn reach(weight: impl Into<f64>) -> String {
    let weight = weight.into();
    if weight > 0. && weight < 0.001 {
        "<0.1%".into()
    } else if weight > 0.999 && weight < 1. {
        ">99.9%".into()
    } else {
        format!("{:.1}%", weight * 100.)
    }
}

fn legend(ui: &Ui, r: Rect, node: &Decision, focused: bool) {
    if node.missing_ev > 0. {
        let missing = if node.missing_ev > 0.999 {
            ">99.9%".into()
        } else {
            reach(node.missing_ev)
        };
        label(
            ui,
            r.left_top() + vec2(0., 12.),
            format!("Mix hidden · {missing} of deals lack EVs and are skipped"),
            13.,
            GOLD,
        );
    } else {
        action_mix(ui, r, node, focused);
    }
    let narrow = r.width() < 510.;
    let line = ui.painter().text(
        r.right_bottom()
            - if narrow {
                vec2(0., 21.)
            } else {
                vec2(131., 12.)
            },
        Align2::RIGHT_CENTER,
        format!("Line  {}", reach(node.line_probability)),
        FontId::proportional(13.),
        MUTED,
    );
    ui.interact(line, ui.make_persistent_id("line probability"), Sense::hover())
        .on_hover_ui(|ui| {
            ui.label("Chance of reaching this decision from the street start, including both players’ actions and card conflicts.");
            ui.label(format!("Opponent’s own reach before card removal  {}", reach(node.opponent_reach)));
        });
    let count = node.hands.len();
    right(
        ui,
        r.right_bottom() - vec2(0., if narrow { 5. } else { 12. }),
        if count == 1 {
            "1 live combo".into()
        } else {
            format!("{count} live combos")
        },
        13.,
        MUTED,
    );
}

// Lay out the action buttons and their legend in matching rows, in native order.
fn action_slot(r: Rect, i: usize, count: usize, height: f32, gap: f32, focused: bool) -> Rect {
    let first = if !focused && count > 3 {
        count.div_ceil(2)
    } else {
        count
    };
    let (row, col, columns) = if i < first {
        (0., i, first)
    } else {
        (1., i - first, count - first)
    };
    let step = (r.width() + 8.) / columns as f32;
    rect(
        r.left() + col as f32 * step,
        r.top() + row * (height + gap),
        step - 8.,
        height,
    )
}

fn action_mix(ui: &Ui, r: Rect, node: &Decision, focused: bool) {
    for (i, f) in node.mix.iter().enumerate() {
        let (name, col) = action(&node.actions[i], i);
        let area = action_slot(
            r,
            i,
            node.mix.len(),
            if focused { 32. } else { 24. },
            0.,
            focused,
        );
        ui.interact(
            area,
            ui.make_persistent_id(("range frequency", i)),
            Sense::hover(),
        )
        .on_hover_text(format!(
            "How often the whole range plays {name} at this decision"
        ));
        if focused {
            ui.painter().rect_filled(area, 6, WELL);
            let center = area.center_top();
            ui.painter().text(
                center + vec2(0., 8.),
                Align2::CENTER_CENTER,
                &name,
                fit(ui, &name, 14., area.width() - 6.),
                col,
            );
            ui.painter().text(
                center + vec2(0., 24.),
                Align2::CENTER_CENTER,
                reach(*f),
                bold(13.),
                TEXT,
            );
            continue;
        }
        let x = area.left();
        let y = area.center().y;
        let w = area.width();
        if node.mix.len() > 3 {
            ui.painter()
                .rect_filled(area.shrink2(vec2(0., 1.)), 5, WELL);
            let share = reach(*f);
            let bounds = ui.painter().text(
                area.right_center() - vec2(5., 0.),
                Align2::RIGHT_CENTER,
                share,
                bold(13.),
                TEXT,
            );
            ui.painter().text(
                area.left_center() + vec2(5., 0.),
                Align2::LEFT_CENTER,
                &name,
                fit(ui, &name, 14., bounds.left() - x - 9.),
                col,
            );
            continue;
        }
        ui.painter().rect_filled(rect(x, y - 5., 10., 10.), 3, col);
        let text = format!("{name}  {}", reach(*f));
        ui.painter().text(
            pos2(x + 16., y),
            Align2::LEFT_CENTER,
            &text,
            fit(ui, &text, if w < 136. { 12. } else { 14. }, w - 12.),
            TEXT,
        );
    }
}

fn details(
    ui: &Ui,
    r: Rect,
    node: &Decision,
    selected: &mut usize,
    lesson: Option<&Lesson>,
) -> (Rect, Rect) {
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
        response.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                true,
                active,
                card_names(&node.hands[*index].cards),
            )
        });
        if response.has_focus() {
            outline(ui, cr.expand(2.), 8, TEXT);
        }
        ui.painter()
            .rect_filled(cr, 6, if active { rgb(26, 65, 68) } else { WELL });
        outline(
            ui,
            cr,
            6,
            if active {
                MINT
            } else if response.hovered() || response.has_focus() {
                MUTED
            } else {
                LINE
            },
        );
        combo(ui, cr, node.hands[*index].cards);
    }
    let hand = &node.hands[*selected];
    let h = if compact || r.width() < 275. {
        70.
    } else {
        90.
    };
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
    let share = ui.painter().text(
        pos2(meta, y + 47. + h * 0.72),
        Align2::LEFT_CENTER,
        format!("Deal share  {}", grid::percent(hand.deal_share)),
        FontId::proportional(13.),
        MUTED,
    );
    ui.interact(share, ui.make_persistent_id("deal share"), Sense::hover())
        .on_hover_ui(|ui| {
            ui.label("Chance of holding these two cards at this decision. It includes both ranges, prior actions and which opposing cards are still possible.");
            ui.label(format!("This hand’s own reach before card removal  {}", reach(hand.weight)));
        });
    let table_top = top + group.len().div_ceil(3) as f32 * row + 20.;
    let note = r.with_min_y(r.bottom() - if compact { 106. } else { 128. });
    action_table(
        ui,
        r.with_min_y(table_top).with_max_y(note.top() - 8.),
        node,
        hand,
        |frequency, ev| (reach(frequency), ev_text(ev)),
    );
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
    let space = r
        .with_min_y(table_top + 36. + node.actions.len() as f32 * 43.)
        .with_max_y(note.top() - 8.);
    (note, space)
}

fn ev_text(ev: impl Into<f64>) -> String {
    let rounded = format!("{:.3}", ev.into());
    if rounded == "-0.000" {
        "0.000".into()
    } else {
        rounded
    }
}

fn action_table(
    ui: &Ui,
    r: Rect,
    node: &Decision,
    hand: &Hand,
    values: fn(f32, f32) -> (String, String),
) {
    let x = r.left();
    let y = r.top();
    let freq = x + r.width() * 0.64;
    label(ui, pos2(x, y + 9.), "Action", 13., MUTED);
    right(ui, pos2(freq, y + 9.), "Frequency", 13., MUTED);
    right(ui, pos2(r.right(), y + 9.), "EV (bb)", 13., MUTED);
    let row = ((r.height() - 24.) / node.actions.len() as f32).min(43.);
    for (i, a) in node.actions.iter().enumerate() {
        let (name, col) = action(a, i);
        let mid = y + 24. + (i as f32 + 0.37) * row;
        let f = hand.frequency[i];
        ui.painter().text(
            pos2(x, mid),
            Align2::LEFT_CENTER,
            &name,
            fit(ui, &name, 14., freq - x - 56.),
            col,
        );
        let (share, ev) = values(f, hand.ev[i]);
        right(ui, pos2(freq, mid), share, 15., TEXT);
        ui.painter().text(
            pos2(r.right(), mid),
            Align2::RIGHT_CENTER,
            &ev,
            fit(ui, &ev, 15., r.right() - freq - 5.),
            TEXT,
        );
        let track = rect(x, mid + row * 0.33, r.width(), 4.);
        ui.painter().rect_filled(track, 2, LINE);
        ui.painter()
            .rect_filled(track.with_max_x(x + track.width() * f), 2, col);
    }
}
