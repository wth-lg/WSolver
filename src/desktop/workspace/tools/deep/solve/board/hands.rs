mod range;
use super::super::{
    class_index, combo_index,
    result::{percent, price},
};
use super::*;
use crate::desktop::{
    model::class,
    workspace::tools::table::hands::{Grid, action_color},
};
use chop_solver::equity::combo_cards;
pub(super) use range::Range;
use std::sync::Arc;
use wsolver::table::external::board::{Analysis, Policy};

#[derive(Default)]
struct Row {
    freq: Vec<f64>,
    mass: f64,
    hands: Vec<usize>,
}

pub(in crate::desktop::workspace::tools) enum Change {
    Back,
    Pick,
    Practice(super::drill::Group),
}

pub(in crate::desktop::workspace::tools) struct Chart {
    source: Arc<Range>,
    bands: Option<bands::Bands>,
    filtering: bool,
    which: usize,
    groups: Vec<Row>,
    class: usize,
    chosen: usize,
    total: usize,
    focus: bool,
}

fn legend(ui: &Ui, g: Rect, actions: &[Move]) -> String {
    let raises = actions
        .iter()
        .filter(|a| matches!(a, Move::RaiseTo(_)))
        .count();
    let facing = actions.contains(&Move::Fold);
    let mut text = String::new();
    let mut x = g.left();
    let mut prev = None;
    for &a in actions {
        let tone = action_color(actions, a);
        if prev == Some(tone) {
            continue;
        }
        prev = Some(tone);
        let name = match a {
            Move::Fold => "Fold",
            Move::Call => "Call",
            Move::Check => "Check",
            Move::RaiseTo(_) if raises == 1 => {
                if facing {
                    "Raise"
                } else {
                    "Bet"
                }
            }
            Move::RaiseTo(_) if tone == GOLD => {
                if facing {
                    "Smallest raise"
                } else {
                    "Smallest bet"
                }
            }
            Move::RaiseTo(_) => {
                if facing {
                    "Larger raises"
                } else {
                    "Larger bets"
                }
            }
        };
        if !text.is_empty() {
            text.push_str(", ");
        }
        text.push_str(name);
        let y = g.bottom() - 11.;
        ui.painter().rect_filled(rect(x, y - 5., 12., 10.), 3, tone);
        ui.painter()
            .text(pos2(x + 19., y), Align2::LEFT_CENTER, name, bold(14.), TEXT);
        x += match a {
            Move::RaiseTo(_) if raises > 1 => 145.,
            _ => 83.,
        };
    }
    text
}

impl Chart {
    pub(in crate::desktop::workspace::tools) fn joint(
        r: &wsolver::table::turn::Reading,
        cards: Vec<Card>,
        who: &'static str,
        hand: [Card; 2],
        name: impl Fn(&wsolver::table::turn::Price) -> String,
    ) -> Option<Self> {
        let d = r.decision();
        let moves = r.range()?;
        let actions = moves.iter().map(|m| m.action).collect();
        let names = moves.iter().map(name).collect();
        let mut grid = Range::new(cards, who, actions, names);
        for pair in d.hands.iter().filter(|h| h.reach > 0.) {
            let moves = r.hand(pair.combo)?;
            grid.set(
                pair.combo as usize,
                pair.reach / d.reach,
                moves.iter().map(|m| [m.frequency, m.net]),
            );
        }
        Some(Self::new(grid, hand))
    }
    pub(super) fn new(p: Range, hand: [Card; 2]) -> Self {
        Self::select(Arc::new(p), hand, None, 0)
    }

    fn select(p: Arc<Range>, hand: [Card; 2], bands: Option<bands::Bands>, which: usize) -> Self {
        let mut groups = (0..169).map(|_| Row::default()).collect::<Vec<_>>();
        let mut total = 0;
        let mut keep = [false; 1326];
        if let Some(b) = &bands {
            for &id in b.ids(which) {
                keep[id] = true;
            }
        }
        for (h, weight) in p.hands() {
            if which != 0 && !keep[h] {
                continue;
            }
            let row = &mut groups[class_index(h).unwrap()];
            row.hands.push(h);
            row.mass += weight;
            row.freq.resize(p.actions.len(), 0.);
            for (sum, &[x, _]) in row.freq.iter_mut().zip(p.moves(h)) {
                *sum += weight * x;
            }
            total += 1;
        }
        for row in &mut groups {
            for v in &mut row.freq {
                *v /= row.mass;
            }
            row.hands.sort_unstable_by(|&a, &b| {
                p.weight(b).total_cmp(&p.weight(a)).then_with(|| b.cmp(&a))
            });
        }
        let id = combo_index(hand[0], hand[1]);
        let mut class = class_index(id).unwrap();
        if which != 0 && groups[class].hands.is_empty() {
            class = groups
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.mass.total_cmp(&b.1.mass))
                .unwrap()
                .0;
        }
        let chosen = groups[class]
            .hands
            .iter()
            .position(|&h| h == id)
            .unwrap_or(0);
        Self {
            source: p,
            groups,
            class,
            chosen,
            total,
            focus: true,
            bands,
            which,
            filtering: false,
        }
    }

    pub(in crate::desktop::workspace::tools) fn show(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        hand: &mut [Card; 2],
    ) -> Option<Change> {
        let p = &self.source;
        if self.filtering {
            if let Some(choice) = self
                .bands
                .as_mut()
                .unwrap()
                .show(ui, head, area, self.which)
            {
                if let bands::Choice::Pick(i) = choice {
                    let cards = self.groups[self.class]
                        .hands
                        .get(self.chosen)
                        .map(|&h| combo_cards(h))
                        .unwrap_or(*hand);
                    *self = Self::select(p.clone(), cards, self.bands.take(), i);
                }
                self.filtering = false;
                ui.ctx().request_discard("Review the selected hands");
            }
            return None;
        }
        heading(ui, head.left_center(), "Browse hands", 19., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 160.),
            "Keep current",
            None,
        ) || key(ui, Key::Escape)
            || key(ui, Key::G)
        {
            return Some(Change::Back);
        }
        let mid = area.left() + area.width() * 0.535;
        let left = area.with_max_x(mid - 6.);
        let detail = area.with_min_x(mid + 6.);
        panel(ui, left);
        panel(ui, detail);
        let g = left.shrink(16.);
        let prev = self.class;
        let grid = Grid {
            actions: &p.actions,
            focus: self.focus,
            pool: None,
        };
        grid.draw(ui, g.with_max_y(g.bottom() - 40.), &mut self.class, |i| {
            let row = &self.groups[i];
            (row.mass > 0.).then_some(row.freq.as_slice())
        });
        self.focus = false;
        if self.class != prev {
            self.chosen = 0;
            ui.ctx().request_discard("Inspect another group");
        }
        let total = format!("{} two-card hands", self.total);
        let key_text = legend(ui, g, &p.actions);

        let dx = if self.which > 0 { 45. } else { 52. };
        for (i, &c) in p.cards.iter().enumerate() {
            card_badge(
                ui,
                rect(
                    head.left() + 162. + i as f32 * dx,
                    head.center().y - 14.,
                    dx - 5.,
                    28.,
                ),
                c,
            );
        }
        if self.which == 0 {
            right(ui, head.right_center() - vec2(356., 0.), &total, 14., MUTED);
        } else {
            let start = rect(head.right() - 504., head.top(), 164., head.height());
            right(
                ui,
                start.left_center() - vec2(12., 0.),
                format!("{} hands", self.total),
                14.,
                MUTED,
            );
            if self.total < 5 {
                let note = "Need 5 to practice";
                label(ui, start.left_center() + vec2(14., 0.), note, 14., MUTED);
                readout(ui, start, "group size", || note.into());
            } else if button(ui, start, "Practice group", None) || key(ui, Key::P) {
                let ids = self.bands.as_ref().unwrap().ids(self.which);
                return Some(Change::Practice(super::drill::Group::new(
                    bands::NAMES[self.which],
                    ids,
                )));
            }
        }
        let row = &self.groups[self.class];
        let b = detail.shrink(18.);
        let at = |y| b.min + vec2(0., y);
        let title = class(self.class);
        let count = row.hands.len();
        let weight = format!("{} of the range", percent(row.mass));
        heading(ui, at(13.), &title, 22., TEXT);
        right(ui, b.right_top() + vec2(0., 12.), &weight, 15., MINT);
        let who = p.who;
        let sets = format!("{who}    ·    {count} available");
        label(ui, at(48.), &sets, 15., MUTED);
        let filter = rect(b.right() - 147., b.top() + 31., 147., 34.);
        if button(
            ui,
            filter,
            "Filter hands",
            (self.which != 0).then_some(BLUE),
        ) || key(ui, Key::F)
        {
            self.bands.get_or_insert_with(|| bands::Bands::new(p));
            self.filtering = true;
            ui.ctx().request_discard("View made hands and draws");
            return None;
        }
        let explain = if self.which == 0 {
            "Choose a square to see its suits. Each bar shows how often this group plays each move."
                .to_owned()
        } else {
            self.bands.as_ref().unwrap().summary(self.which)
        };
        paragraph(ui, b.with_min_y(b.top() + 72.), &explain, TEXT);
        readout(
            ui,
            b.with_max_y(b.top() + 119.),
            "available combinations",
            || {
                format!(
                    "{total}. {title}. {weight}. {sets}. Board {}. Bars from left to right. {key_text}. {explain}",
                    card_names(&p.cards)
                )
            },
        );
        if count == 0 {
            let why = if self.which == 0 {
                "No compatible cards in this group reached the decision on these deals. Choose another square."
            } else {
                "No hands here match this filter. Choose another square or select All hands in Filter hands."
            };
            paragraph(ui, b.with_min_y(b.top() + 154.), why, MUTED);
            readout(ui, b.with_min_y(b.top() + 148.), "no suits", || why.into());
            return None;
        }
        let field = b.with_min_y(b.top() + 126.).with_max_y(b.bottom() - 103.);
        let dx = (field.width() + 6.) / 4.;
        let dy = ((field.height() + 6.) / 3.).min(112.);
        for (i, &id) in row.hands.iter().enumerate() {
            let cards = combo_cards(id);
            let r = rect(
                field.left() + dx * (i % 4) as f32,
                field.top() + dy * (i / 4) as f32,
                dx - 6.,
                dy - 6.,
            );
            let hit = hit(ui, r, ("board combo", id));
            hit.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("Inspect {}", card_names(&cards)),
                )
            });
            if hit.clicked() {
                self.chosen = i;
                ui.ctx().request_discard("Select exact suits");
            }
            ui.painter().rect_filled(r, 9, WELL);
            if i == self.chosen || hit.has_focus() || hit.hovered() {
                outline(ui, r, 9, if i == self.chosen { MINT } else { TEXT });
            }
            let w = ((r.width() - 16.) / 2.).min((r.height() - 13.) * 0.71);
            for (j, c) in cards.into_iter().enumerate() {
                let center = r.center() + vec2((w + 5.) * (j as f32 - 0.5), 0.);
                card(ui, Rect::from_center_size(center, vec2(w, 1.4 * w)), c);
            }
        }
        let id = row.hands[self.chosen];
        let cards = combo_cards(id);
        let weight = p.weight(id);
        let (i, &[freq, net]) = p
            .moves(id)
            .iter()
            .enumerate()
            .max_by(|a, b| a.1[0].total_cmp(&b.1[0]))
            .unwrap();
        let action = &p.names[i];
        let common = format!("{action}    ·    {}", percent(freq));
        let value = format!("{} bb net", price(net));
        heading(
            ui,
            b.left_bottom() - vec2(0., 68.),
            &common,
            17.,
            action_color(&p.actions, p.actions[i]),
        );
        label(ui, b.left_bottom() - vec2(0., 33.), &value, 14., TEXT);
        let rare = weight < prices::RARE;
        let rarity = if rare { "Rare hand" } else { "This hand" };
        let share = format!("{rarity}    ·    {}", percent(weight));
        right(
            ui,
            b.right_bottom() - vec2(0., 33.),
            &share,
            14.,
            if rare { GOLD } else { MUTED },
        );
        let text = format!(
            "Selected {}. {common}. {value}. {share} of the range.",
            card_names(&cards)
        );
        readout(
            ui,
            b.with_min_y(b.bottom() - 88.),
            "chosen combination",
            || text.clone(),
        );
        let go = rect(head.right() - 330., head.top(), 160., head.height());
        if button(ui, go, "Use this hand", Some(MINT)) || key(ui, Key::Enter) {
            *hand = cards;
            return Some(Change::Pick);
        }
        None
    }
}
