use super::*;
use chop_solver::equity::{COMBOS, combo_index};
use wsolver::three::physical::Hand;

struct Entry {
    cards: [Card; 2],
    flop: f64,
    turn: f64,
    delta: f64,
}

pub(super) struct List {
    pub visible: bool,
    groups: [Vec<Entry>; 3],
    group: usize,
    column: usize,
    page: usize,
}

fn choice(ui: &Ui, b: Rect, name: &str, selected: bool, tint: Color32) -> bool {
    let pick = keyed_button(ui, b, name, selected.then_some(tint), name);
    pick.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, name));
    ui.ctx()
        .accesskit_node_builder(pick.id, |node| node.set_selected(selected));
    pick.clicked()
}

impl List {
    pub(super) fn new(flop: &[Hand], turn: &[Hand]) -> Self {
        let mut rates = [None; COMBOS];
        let key = |[a, b]: [Card; 2]| combo_index(a.min(b), a.max(b));
        for h in flop {
            rates[key(h.cards)] = Some(h.policy[1]);
        }
        let mut groups: [Vec<Entry>; 3] = Default::default();
        for h in turn {
            if let Some(flop) = rates[key(h.cards)] {
                let turn = h.policy[1];
                let delta = (turn - flop) * 100.;
                let group = if delta > 0.001 {
                    0
                } else if delta < -0.001 {
                    1
                } else {
                    2
                };
                groups[group].push(Entry {
                    cards: h.cards,
                    flop,
                    turn,
                    delta,
                });
            }
        }
        let mut list = Self {
            visible: false,
            groups,
            group: 0,
            column: 2,
            page: 0,
        };
        list.order(2);
        list
    }

    fn order(&mut self, column: usize) {
        self.page = 0;
        self.column = column;
        let key = |v: &Entry| [v.flop, v.turn, v.delta.abs()][column];
        for rows in &mut self.groups {
            rows.sort_unstable_by(|a, b| key(b).total_cmp(&key(a)).then(a.cards.cmp(&b.cards)));
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, body: Rect, board: &[Card]) -> Option<picker::Choice> {
        let x = body.left();
        let y = body.top();
        let title = "Which hands shove more often on the turn?";
        let sub = "Both boards start with all hands. Rates within 0.001 percentage points count as little change. Choose a column to sort, then a hand.";
        heading(ui, pos2(x, y + 15.), title, 23., TEXT);
        label(ui, pos2(x, y + 48.), sub, 14., MUTED);
        readout(ui, body.with_max_y(y + 63.), "report", || {
            format!("{title} {sub}")
        });
        if button(
            ui,
            rect(body.right() - 152., y, 152., 37.),
            "Back to hand",
            None,
        ) || escape(ui)
        {
            return Some(picker::Choice::Keep);
        }
        let width = (body.width() + 10.) / 3.;
        for (i, name) in ["More often", "Less often", "Little change"]
            .iter()
            .enumerate()
        {
            let tab = rect(x + i as f32 * width, y + 75., width - 10., 39.);
            let label = format!("{name}   ·   {}", self.groups[i].len());
            if choice(ui, tab, &label, self.group == i, MINT) {
                self.group = i;
                self.page = 0;
                ui.ctx().request_discard("Compare another group");
            }
        }

        let col = |i: usize| x + body.width() * [0., 0.17, 0.47, 0.77, 1.][i];
        heading(ui, pos2(x + 20., y + 150.), "Hand", 16., TEXT);
        for (i, label) in ["Flop shove", "Turn shove", "Change in points"]
            .iter()
            .enumerate()
        {
            let mut b = rect(col(i + 1), y + 132., col(i + 2) - col(i + 1) - 15., 36.);
            if i < 2 {
                deal(ui, b.with_max_x(b.left() + 111.), &board[..3 + i], 30.);
                b.min.x += 117.;
            }
            if choice(ui, b, label, self.column == i, BLUE) {
                self.order(i);
                ui.ctx().request_discard("Sort the hand comparison");
            }
        }

        let rows = &self.groups[self.group];
        let table = body.with_min_y(y + 181.).with_max_y(body.bottom() - 59.);
        let per = ((table.height() / 51.).floor() as usize).max(1);
        let pages = rows.len().div_ceil(per).max(1);
        self.page = self.page.min(pages - 1);
        let start = self.page * per;
        let end = (start + per).min(rows.len());
        let height = table.height() / per as f32;
        for (i, entry) in rows[start..end].iter().enumerate() {
            let r = rect(
                x,
                table.top() + i as f32 * height,
                table.width(),
                height - 3.,
            );
            let pick = hit(ui, r, ("compare cards", entry.cards));
            let hot = pick.has_focus() || pick.hovered();
            ui.painter().rect_filled(
                r,
                8,
                if hot {
                    LINE
                } else if i % 2 == 0 {
                    PANEL
                } else {
                    WELL
                },
            );
            if pick.has_focus() {
                outline(ui, r, 8, TEXT);
            }
            let mid = r.center().y;
            deal(ui, r.with_max_x(col(1) - 15.), &entry.cards, height - 15.);
            let mut description = String::new();
            for (j, (v, street)) in [(entry.flop, "Flop"), (entry.turn, "Turn")]
                .into_iter()
                .enumerate()
            {
                let bar = rect(col(j + 1), mid - 4., col(j + 2) - col(j + 1) - 117., 8.);
                ui.painter().rect_filled(bar, 4, LINE);
                ui.painter().rect_filled(
                    bar.with_max_x(bar.left() + v as f32 * bar.width()),
                    4,
                    if j == 0 { BLUE } else { MINT },
                );
                let rate = walk::frequency(v);
                right(ui, pos2(col(j + 2) - 31., mid), &rate, 16., TEXT);
                description.push_str(&format!("{street} shove {rate}. "));
            }
            let (change, tone) = if self.group == 2 {
                ("Within 0.001".to_owned(), MUTED)
            } else {
                (
                    format!("{:+.3}", entry.delta),
                    if entry.delta > 0. { MINT } else { GOLD },
                )
            };
            right(ui, pos2(r.right() - 28., mid), &change, 17., tone);
            let name = format!("Compare {}", card_names(&entry.cards));
            pick.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            ui.ctx().accesskit_node_builder(pick.id, |node| {
                node.set_description(format!("{description}{change} percentage points."))
            });
            if pick.clicked() {
                return Some(picker::Choice::Use(entry.cards));
            }
        }
        let shown = if end == start {
            "No hands".to_string()
        } else if end - start == 1 {
            format!("Hand {end}")
        } else {
            format!("Hands {}–{end}", start + 1)
        };
        let info = format!(
            "{shown} of {}   ·   Page {} of {pages}",
            rows.len(),
            self.page + 1
        );
        let y = body.bottom() - 40.;
        label(ui, pos2(x, y + 18.), &info, 15., MUTED);
        readout(ui, rect(x, y, 354., 36.), "page", || info.clone());
        for (i, (name, page)) in [
            ("First", 0),
            ("Previous", self.page.saturating_sub(1)),
            ("Next", (self.page + 1).min(pages - 1)),
            ("Last", pages - 1),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(body.right() - 457. + i as f32 * 117., y, 106., 36.);
            if page != self.page && button(ui, b, name, None) {
                self.page = page;
                ui.ctx().request_discard("Page through hands");
            }
        }
        None
    }
}
