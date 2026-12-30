use super::super::super::super::super::{Grid, color};
use super::{Decision, FULL, bb, key, result::rate};
use crate::desktop::{
    model::{class, class_index},
    paint::*,
};
use chop_solver::equity::combo_cards;
use eframe::egui::*;
use wsolver::table::Action;

#[derive(Default)]
struct Group {
    reach: f64,
    mix: [f64; 2],
    ids: Vec<usize>,
}

pub(super) struct GridView {
    rows: Vec<Group>,
    selected: usize,
    focus: bool,
    amount: u32,
}

pub(super) fn cards(id: u16) -> [u8; 2] {
    let [a, b] = combo_cards(usize::from(id));
    if a / 4 < b / 4 { [b, a] } else { [a, b] }
}

impl GridView {
    pub fn new(d: &Decision, pair: [u8; 2], amount: u32) -> Self {
        let mut rows: Vec<Group> = (0..169).map(|_| Group::default()).collect();
        for (i, h) in d.hands.iter().enumerate() {
            let g = &mut rows[class_index(cards(h.combo))];
            g.reach += h.reach;
            for (v, a) in g.mix.iter_mut().zip(&h.offers) {
                *v += h.reach * a.frequency
            }
            g.ids.push(i);
        }
        for g in &mut rows {
            if g.reach > 0. {
                g.mix.iter_mut().for_each(|v| *v /= g.reach)
            }
            g.ids.sort_by_key(|&i| cards(d.hands[i].combo));
        }
        Self {
            rows,
            selected: class_index(pair),
            focus: true,
            amount,
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        area: Rect,
        board: &[u8],
        d: &Decision,
    ) -> Option<Option<[u8; 2]>> {
        if button(
            ui,
            row.with_min_x(row.right() - 156.),
            "Back to results",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(None);
        }
        let top = format!(
            "{}   ·   {} hands   ·   River betting allowed",
            FULL[d.seat],
            d.hands.len()
        );
        heading(ui, row.left_center(), &top, 18., TEXT);
        readout(ui, row.with_max_x(row.left() + 534.), "hand count", || {
            top.clone()
        });
        let split = area.left() + area.width() * 0.536;
        let a = area.with_max_x(split - 7.);
        let b = area.with_min_x(split + 7.);
        panel(ui, a);
        panel(ui, b);
        let a = a.shrink(17.);
        let b = b.shrink(18.);
        let first = &d.hands[0].offers;
        let actions = [first[0].action, first[1].action];
        let (quiet, active) = if actions[0] == Action::Fold {
            ("Fold", "Call")
        } else {
            ("Check", "Bet")
        };
        let price = format!("{active} {} bb", bb(self.amount));
        heading(ui, a.min + vec2(0., 10.), quiet, 17., color(actions[0]));
        right(
            ui,
            a.right_top() + vec2(0., 10.),
            &price,
            17.,
            color(actions[1]),
        );
        let grid = Grid {
            actions: &actions,
            focus: std::mem::take(&mut self.focus),
            pool: None,
        };
        grid.draw(
            ui,
            a.with_min_y(a.top() + 36.).with_max_y(a.bottom() - 48.),
            &mut self.selected,
            |i| {
                let g = &self.rows[i];
                (g.reach > 0.).then_some(&g.mix)
            },
        );
        let tip = "Use arrows or click a square. Then pick the exact suits.";
        label(ui, a.left_bottom() - vec2(0., 15.), tip, 14., MUTED);
        readout(ui, a.with_min_y(a.bottom() - 35.), "hands key", || {
            format!("{quiet}. {price}. {tip}")
        });
        let chosen = class(self.selected);
        let g = &self.rows[self.selected];
        let name = match (self.selected / 13).cmp(&(self.selected % 13)) {
            std::cmp::Ordering::Equal => "Pocket pair",
            std::cmp::Ordering::Less => "Same suit",
            std::cmp::Ordering::Greater => "Different suits",
        };
        for (i, &c) in board.iter().enumerate() {
            card(ui, rect(b.left() + i as f32 * 44., b.top(), 38., 53.), c);
        }
        let x = b.left() + 44. * board.len() as f32 + 14.;
        heading(ui, pos2(x, b.top() + 13.), &chosen, 22., TEXT);
        label(ui, pos2(x, b.top() + 40.), name, 14., MUTED);
        let msg = if g.reach > 0. {
            format!(
                "{} hands   ·   {active} {} on average",
                g.ids.len(),
                rate(g.mix[1])
            )
        } else if g.ids.is_empty() {
            "No available hands here".into()
        } else {
            "This group never reaches the decision".into()
        };
        heading(ui, b.min + vec2(0., 82.), &msg, 17., TEXT);
        readout(ui, b.with_max_y(b.top() + 94.), "hand class", || {
            format!("Board {}. {chosen}. {name}. {msg}.", card_names(board))
        });
        let tile_width = (b.width() + 8.) / 2.;
        let step = ((b.height() - 154.) / 6.).min(79.);
        for (k, &i) in g.ids.iter().enumerate() {
            let h = &d.hands[i];
            let pair = cards(h.combo);
            let r = rect(
                b.left() + (k % 2) as f32 * tile_width,
                b.top() + 105. + (k / 2) as f32 * step,
                tile_width - 8.,
                step - 6.,
            );
            let response = keyed_button(ui, r, "", None, ("turn comparison", h.combo));
            let freq = if h.reach > 0. {
                rate(h.offers[1].frequency)
            } else {
                "Off path".into()
            };
            response.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("Choose {}. {active} {freq}", card_names(&pair)),
                )
            });
            let height = (r.height() - 7.).min(53.);
            for (j, c) in pair.into_iter().enumerate() {
                card(
                    ui,
                    rect(
                        r.left() + 9. + j as f32 * (height * 0.73 + 5.),
                        r.center().y - height / 2.,
                        height * 0.73,
                        height,
                    ),
                    c,
                );
            }
            right(
                ui,
                r.right_center() - vec2(11., 0.),
                freq,
                15.,
                color(actions[1]),
            );
            if response.clicked() {
                return Some(Some(pair));
            }
        }
        let detail = "Averages give more weight to hands more likely here.";
        let r = b.with_min_y(b.bottom() - 41.);
        paragraph(ui, r, detail, MUTED);
        readout(ui, r, "averaging", || detail.into());
        None
    }
}
