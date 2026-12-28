use super::game::{Game, Next, available};
use crate::desktop::{fields, model::chips, paint::*};
use chop_solver::tree::Kind;
use eframe::egui::*;
use wsolver::Stop;

pub(super) struct Report {
    game: Game,
    node: usize,
    search: String,
    matches: Vec<usize>,
    selected: Option<usize>,
}

pub(super) fn number(value: f64) -> String {
    if value != 0. && (value.abs() < 0.00001 || value.abs() >= 10000.) {
        return format!("{value:.3e}");
    }
    format!("{value:.5}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

pub(super) fn frequency(p: f64) -> String {
    if p > 0. && p < 0.0001 {
        "<0.01%".into()
    } else if p < 1. && p > 0.9999 {
        ">99.99%".into()
    } else {
        format!("{:.2}%", 100. * p)
    }
}

impl Report {
    pub fn new(game: Game) -> Self {
        let mut report = Self {
            game,
            node: 0,
            search: String::new(),
            matches: Vec::new(),
            selected: None,
        };
        report.filter();
        report
    }

    fn filter(&mut self) {
        let node = &self.game.solution.nodes[self.node];
        let query = self.search.trim().to_ascii_lowercase();
        self.matches.clear();
        for (i, hand) in self.game.hands[node.player].iter().enumerate() {
            if hand.keys.iter().any(|key| key.starts_with(&query)) {
                self.matches.push(i);
            }
        }
        self.selected = self
            .matches
            .iter()
            .copied()
            .find(|&i| available(&node.combos[i]))
            .or_else(|| self.matches.first().copied());
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, gap: f32) {
        let top = r.with_max_y(r.top() + (r.height() * 0.34).clamp(186., 226.));
        self.overview(ui, top, gap);
        let detail = r.with_min_y(top.bottom() + gap);
        panel(ui, detail);
        let inner = detail.shrink(14.);
        let path = inner.with_max_y(inner.top() + 32.);
        let body = inner.with_min_y(path.bottom() + 14.);
        let list = body.with_max_x(body.left() + body.width() * 0.24);
        ui.painter()
            .vline(list.right() + 12., body.y_range(), Stroke::new(1., LINE));
        self.hands(ui, list);
        let next = self
            .breadcrumbs(ui, path)
            .or_else(|| self.actions(ui, body.with_min_x(list.right() + 24.)));
        if let Some(index) = next {
            self.node = index;
            self.search.clear();
            self.filter();
            ui.ctx().request_discard("Follow three-player action");
        }
    }

    fn overview(&self, ui: &Ui, r: Rect, gap: f32) {
        let s = &self.game.solution;
        let actor = s.nodes[self.node].player;
        let mut put = [0.; 3];
        let mut folded = [false; 3];
        for &(parent, col) in &self.game.paths[self.node].history {
            let node = &s.nodes[parent];
            let a = &node.actions[col];
            let i = node.player;
            put[i] = a.amount;
            folded[i] = a.kind == Kind::Fold;
        }
        let pot = self.game.pot + put.iter().sum::<f32>();
        let left = r.with_max_x(r.left() + r.width() * 0.33);
        panel(ui, left);
        let b = left.shrink(14.);
        let turn = self.game.board.len() == 4;
        heading(
            ui,
            b.min + vec2(0., 12.),
            if turn { "Turn" } else { "River" },
            18.,
            TEXT,
        );
        right(
            ui,
            b.right_top() + vec2(0., 12.),
            format!("Pot {} bb", chips(pot)),
            15.,
            MINT,
        );
        let w = ((b.width() + 5.) / 5. - 5.).min(47.);
        for (i, &c) in self.game.board.iter().enumerate() {
            card(
                ui,
                rect(b.left() + i as f32 * (w + 5.), b.top() + 34., w, w * 1.36),
                c,
            );
        }
        let note = if turn {
            "Browse turn actions only. EV includes river cards and play."
        } else {
            "No prior side pots. Bets at 95% of the effective stack or more merge into one all-in."
        };
        paragraph(ui, b.with_min_y(b.top() + 45. + w * 1.36), note, MUTED);

        let right_panel = r.with_min_x(left.right() + gap);
        panel(ui, right_panel);
        let table = right_panel.shrink(14.);
        let x = table.left();
        let end = table.right();
        let stack = x + 0.415 * table.width();
        let value = x + 0.705 * table.width();
        let y = table.top() + 9.;
        label(ui, pos2(x, y), "Order", 13., MUTED);
        for (at, name) in [
            (stack, "Behind (bb)"),
            (value, "Start EV (bb)"),
            (end, "Gain (% pot)"),
        ] {
            right(ui, pos2(at, y), name, 13., MUTED);
        }
        let row = (table.height() - 86.) / 3.;
        for i in 0..3 {
            let y = y + 10. + row * (i as f32 + 0.5);
            let color = if actor == i {
                MINT
            } else if folded[i] {
                MUTED
            } else {
                TEXT
            };
            if actor == i {
                ui.painter().rect_filled(
                    rect(x - 6., y - row / 2., table.width() + 12., row),
                    5,
                    rgb(25, 55, 62),
                );
            }
            heading(ui, pos2(x, y), format!("Seat {}", i + 1), 14., color);
            let behind = self.game.stacks[i] - put[i];
            let state = if folded[i] {
                "Folded".into()
            } else if behind == 0. {
                "All-in".into()
            } else {
                chips(behind)
            };
            right(ui, pos2(stack, y), state, 14., color);
            right(ui, pos2(value, y), number(s.values[i]), 14., color);
            right(ui, pos2(end, y), number(s.gains_pct[i]), 14., color);
        }
        let (stop, col) = match s.stopped {
            Stop::Target => ("Target met", MINT),
            Stop::Iterations => ("Provisional · round limit", GOLD),
            Stop::Deadline => ("Provisional · time limit", GOLD),
        };
        let y = table.bottom() - 49.;
        let unit = if s.iterations == 1 { "round" } else { "rounds" };
        heading(ui, pos2(x, y), stop, 14., col);
        right(
            ui,
            pos2(end, y),
            format!(
                "Mean gain {}%  ·  {} {unit}",
                number(s.exploitability_pct),
                s.iterations
            ),
            14.,
            TEXT,
        );
        paragraph(
            ui,
            table.with_min_y(y + 11.),
            "Gain is what one seat can add alone, as a % of the starting pot. A low mean doesn’t prove equilibrium.",
            MUTED,
        );
    }

    fn breadcrumbs(&self, ui: &Ui, r: Rect) -> Option<usize> {
        let history = &self.game.paths[self.node].history;
        if history.is_empty() {
            heading(ui, r.left_center(), "Starting decision", 17., TEXT);
            right(
                ui,
                r.right_center(),
                "Choose an action to follow the line",
                14.,
                MUTED,
            );
            return None;
        }
        if button(ui, r.with_max_x(r.left() + 73.), "Start", None) {
            return Some(0);
        }
        let step = ((r.width() - 82.) / history.len() as f32).min(150.);
        for (i, &(parent, col)) in history.iter().enumerate() {
            let node = &self.game.solution.nodes[parent];
            let (name, color) = action(&node.actions[col], col);
            let title = format!("S{}  ·  {name}", node.player + 1);
            let tile = rect(
                r.left() + 82. + step * i as f32,
                r.top(),
                step - 8.,
                r.height(),
            );
            if let Some(&(to, _)) = history.get(i + 1) {
                if button(ui, tile, &title, None) {
                    return Some(to);
                }
            } else {
                ui.painter().rect_filled(tile, 7, WELL);
                ui.painter().text(
                    tile.center(),
                    Align2::CENTER_CENTER,
                    title,
                    bold(14.),
                    color,
                );
            }
        }
        None
    }

    fn hands(&mut self, ui: &mut Ui, list: Rect) {
        label(
            ui,
            list.min + vec2(0., 9.),
            "Find  ·  KK or KhKc",
            13.,
            MUTED,
        );
        let search = rect(list.left(), list.top() + 24., list.width(), 31.);
        if fields::input(ui, search, "Three-way combo", &mut self.search, false) {
            if self.search.len() > 16 {
                self.search = "Too long".into();
                ui.ctx().request_discard("Limit combo search");
            }
            self.filter();
        }
        let node = &self.game.solution.nodes[self.node];
        let rows = list.with_min_y(search.bottom() + 9.);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("hands", self.node, &self.search))
                .max_rect(rows),
        );
        child.shrink_clip_rect(rows);
        ScrollArea::vertical().show_rows(&mut child, 32., self.matches.len(), |ui, visible| {
            for row in visible {
                let i = self.matches[row];
                let combo = &node.combos[i];
                let (_, tile) = ui.allocate_space(vec2(rows.width() - 7., 32.));
                let response = hit(ui, tile, ("hand", i));
                if response.clicked() {
                    self.selected = Some(i);
                }
                let active = self.selected == Some(i);
                response.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, true, active, &combo.cards)
                });
                if active || response.hovered() || response.has_focus() {
                    ui.painter()
                        .rect_filled(tile, 6, if active { rgb(33, 69, 74) } else { LINE });
                }
                let live = available(combo);
                heading(
                    ui,
                    tile.left_center() + vec2(9., 0.),
                    &combo.cards,
                    15.,
                    if live { TEXT } else { MUTED },
                );
                right(
                    ui,
                    tile.right_center() - vec2(9., 0.),
                    if live {
                        &self.game.hands[node.player][i].class
                    } else {
                        "—"
                    },
                    14.,
                    MUTED,
                );
            }
        });
    }

    fn actions(&self, ui: &Ui, r: Rect) -> Option<usize> {
        let nodes = &self.game.solution.nodes;
        let node = &nodes[self.node];
        let Some(index) = self.selected else {
            heading(ui, r.min + vec2(0., 22.), "No matching hand", 18., TEXT);
            label(
                ui,
                r.min + vec2(0., 52.),
                "Clear the search to see this seat’s range.",
                14.,
                MUTED,
            );
            return None;
        };
        let combo = &node.combos[index];
        let live = available(combo);
        let x = r.left();
        let w = (r.height() * 0.15).min(52.);
        for (i, c) in self.game.hands[node.player][index]
            .cards
            .into_iter()
            .enumerate()
        {
            card(ui, rect(x + i as f32 * (w + 5.), r.top(), w, w * 1.36), c);
        }
        let name = x + 2. * w + 24.;
        let y = r.top() + w * 0.68;
        heading(
            ui,
            pos2(name, y - 11.),
            format!("Seat {} to act", node.player + 1),
            20.,
            TEXT,
        );
        right(ui, pos2(r.right(), y - 11.), &combo.cards, 16., TEXT);
        let status = if live {
            "Live hand"
        } else if !node.combos.iter().any(available) {
            "No live hands on this line"
        } else if combo.reach <= 0. {
            "Hand never reaches this decision"
        } else {
            "Too little compatible reach for EV"
        };
        label(
            ui,
            pos2(name, y + 14.),
            status,
            14.,
            if live { MINT } else { GOLD },
        );
        let left = x + 0.27 * r.width();
        let freq = x + 0.528 * r.width();
        let ev = x + 0.77 * r.width();
        let y = r.top() + w * 1.36 + 23.;
        label(ui, pos2(x, y), "Action (bb)", 13., MUTED);
        for (col, title) in [(freq, "Frequency"), (ev, "EV (bb)"), (r.right(), "Next")] {
            right(ui, pos2(col, y), title, 13., MUTED);
        }
        let height = ((r.bottom() - y - 44.) / node.actions.len() as f32).min(65.);
        for (i, a) in node.actions.iter().enumerate() {
            let center = y + 14. + height * (i as f32 + 0.5);
            let tile = rect(x, center - height / 2. + 4., left - x - 12., height - 8.);
            let (title, col) = action(a, i);
            let next = match self.game.paths[self.node].next[i] {
                Next::Seat(to) => {
                    if button(ui, tile, &title, Some(col)) {
                        return Some(to);
                    }
                    format!("Seat {}  ›", nodes[to].player + 1)
                }
                Next::River => "River dealt".into(),
                Next::Won => "Hand ends".into(),
                Next::Showdown => "Showdown".into(),
            };
            if !matches!(self.game.paths[self.node].next[i], Next::Seat(_)) {
                heading(ui, tile.left_center(), title, 15., col);
            }
            right(ui, pos2(r.right(), center), next, 14., MUTED);
            if live && let Some(value) = combo.ev[i] {
                let p = combo.strategy[i];
                right(ui, pos2(freq, center - 5.), frequency(p.into()), 15., TEXT);
                let bar = rect(left, center + 9., freq - left, 5.);
                ui.painter().rect_filled(bar, 3, WELL);
                ui.painter()
                    .rect_filled(bar.with_max_x(left + p * bar.width()), 3, col);
                right(ui, pos2(ev, center), number(value.into()), 15., TEXT);
            } else {
                for at in [freq, ev] {
                    right(ui, pos2(at, center), "—", 15., MUTED);
                }
            }
        }
        let note = if live {
            "EV is net of chips put in since the start of this spot."
        } else {
            "Cards may clash with other hands, or this line may be too rare."
        };
        label(ui, pos2(x, r.bottom() - 10.), note, 13., MUTED);
        None
    }
}
