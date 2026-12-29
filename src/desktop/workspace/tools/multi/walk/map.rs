mod grid;
use super::super::matrix::Matrix;
use super::*;
use crate::desktop::{
    deal,
    model::{Cell, class, class_index},
};

pub(super) struct Chart {
    cells: Vec<Cell>,
    selected: usize,
    pub focus: bool,
}

pub(super) enum View {
    Stay,
    Back,
    Inspect(usize),
}

impl Chart {
    pub fn new(a: &Analysis) -> Self {
        let n = a.decision.hands.first().map_or(0, |h| h.policy.len());
        let mut cells: Vec<_> = (0..169)
            .map(|_| Cell {
                indices: Vec::new(),
                mix: vec![0.; n],
                deal_share: 0.,
            })
            .collect();
        for (i, h) in a.decision.hands.iter().enumerate() {
            let cell = &mut cells[class_index(h.cards)];
            cell.indices.push(i);
            if let Some(share) = h.share {
                cell.deal_share += share;
                for (rate, p) in cell.mix.iter_mut().zip(&h.policy) {
                    *rate += share * p;
                }
            }
        }
        for cell in &mut cells {
            if cell.deal_share > 0. {
                for x in &mut cell.mix {
                    *x = (*x / cell.deal_share).min(1.);
                }
            }
        }
        let selected = cells
            .iter()
            .position(|c| c.deal_share > 0.)
            .or_else(|| cells.iter().position(|c| !c.indices.is_empty()))
            .unwrap_or(0);
        Self {
            cells,
            selected,
            focus: true,
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        gap: f32,
        step: &Step,
        node: Node<'_>,
        a: &Analysis,
    ) -> View {
        let left = r.with_max_x(r.left() + (r.width() * 0.545).min(765.));
        let side = r.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, side);
        let left = left.shrink(16.);
        let r = side.shrink(18.);
        let title = format!("Seat {} range", a.decision.seat + 1);
        let matrix = Matrix::new(ui, left, &title, &step.board);
        let colors = colors(node);
        self.grid(ui, &matrix, &colors);
        let foot = left.with_min_y(left.bottom() - 20.);
        let tip = "PgUp / PgDn skip empty hands";
        label(ui, foot.left_center(), tip, 14., MUTED);
        let path = foot.with_min_x(foot.left() + 232.);
        deal::fit(ui, path, &step.label, 14., BLUE);
        readout(ui, path, "map line", || format!("{tip}. {}", step.label));

        if button(
            ui,
            rect(r.right() - 128., r.top(), 128., 36.),
            "Back to play",
            None,
        ) || (ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            return View::Back;
        }
        let cell = &self.cells[self.selected];
        let key = class(self.selected);
        let kind = match (self.selected / 13).cmp(&(self.selected % 13)) {
            std::cmp::Ordering::Equal => "Pair",
            std::cmp::Ordering::Less => "Suited",
            std::cmp::Ordering::Greater => "Offsuit",
        };
        let title = format!("{key}   ·   {kind}");
        heading(ui, r.left_top() + vec2(0., 16.), &title, 22., TEXT);
        let count = cell.indices.len();
        let sub = if count == 0 {
            "No matching hands in this range and board.".into()
        } else {
            let noun = if count == 1 {
                "combination"
            } else {
                "combinations"
            };
            let share = if a.decision.rates.is_none() {
                "Line never played".into()
            } else if cell.deal_share == 0. {
                "Never reaches this decision".into()
            } else {
                format!("{} of the range", frequency(cell.deal_share))
            };
            format!("{count} {noun}   ·   {share}")
        };
        label(ui, r.left_top() + vec2(0., 53.), &sub, 15., MUTED);
        readout(
            ui,
            rect(r.left(), r.top(), r.width() - 135., 64.),
            "map class",
            || format!("{title}. {sub}"),
        );
        if count == 0 {
            let msg = "A hand needs two cards that fit the board and leave a legal deal for the other players. Choose a brighter square to see the combinations.";
            let b = r.with_min_y(r.top() + 93.);
            paragraph(ui, b, msg, MUTED);
            readout(ui, b, "map empty", || msg.into());
            return View::Stay;
        }
        let wide = r.width() >= 575.;
        let cols = if wide { 2 } else { 1 };
        let lines = cell.mix.len().div_ceil(cols);
        let top = r.top() + 80.;
        let h = ((r.height() - 328.) / lines as f32).clamp(24., 48.);
        let w = (r.width() + 10.) / cols as f32;
        for (i, (action, child)) in node.choices().enumerate() {
            let b = rect(
                r.left() + w * (i % cols) as f32,
                top + h * (i / cols) as f32,
                w - 10.,
                h - 3.,
            );
            let name = decision::name(action, node, child);
            let rate = if cell.deal_share > 0. {
                frequency(cell.mix[i])
            } else {
                "—".into()
            };
            let y = b.center().y;
            let p = ui.painter();
            p.rect_filled(b, 6, WELL);
            let c = colors[i];
            p.rect_filled(b.with_max_x(b.left() + 4.).shrink2(vec2(0., 3.)), 2, c);
            let bar = b.shrink2(vec2(10., 0.));
            let bounds = bar.with_max_x(bar.right() - 83.);
            deal::fit(ui, bounds, &name, 15., TEXT);
            if cell.deal_share > 0. {
                let t = rect(
                    bar.left(),
                    b.bottom() - 3.,
                    bar.width() * cell.mix[i] as f32,
                    2.,
                );
                p.rect_filled(t, 1, c);
            }
            right(ui, pos2(bar.right(), y), &rate, 15., c);
            readout(ui, b, ("map mix", i), || format!("{key}. {name}. {rate}"));
        }
        let rest = r.with_min_y(top + h * lines as f32 + 9.);
        self.hands(ui, rest, a, node, &colors)
    }

    fn hands(&self, ui: &Ui, r: Rect, a: &Analysis, node: Node<'_>, colors: &[Color32]) -> View {
        let top = r.top();
        let title = "Choose cards to see each move";
        heading(ui, pos2(r.left(), top + 10.), title, 16., TEXT);
        let locked = self.cells[self.selected]
            .indices
            .iter()
            .any(|&i| a.decision.hands[i].lock.is_some());
        let note = if locked {
            "Gold outlines mark hands with fixed action rates"
        } else if self.cells[self.selected].deal_share > 0. {
            "Net in bb when following the strategy"
        } else {
            "No weight here. Open a hand to explore its options."
        };
        label(ui, pos2(r.left(), top + 33.), note, 14., MUTED);
        readout(ui, r.with_max_y(top + 41.), "choose cards", || {
            format!("{title}. {note}.")
        });
        let ids = &self.cells[self.selected].indices;
        let cols = if r.width() > 564. { 4 } else { 3 };
        let w = (r.width() + 7.) / cols as f32;
        let h = ((r.height() - 43.) / ids.len().div_ceil(cols) as f32).min(75.);
        for (i, &index) in ids.iter().enumerate() {
            let hand = &a.decision.hands[index];
            let b = rect(
                r.left() + w * (i % cols) as f32,
                top + 48. + h * (i / cols) as f32,
                w - 7.,
                h - 5.,
            );
            let resp = hit(ui, b, ("map hand", index));
            let net = a.prices[index]
                .as_ref()
                .map_or_else(|| "—".into(), |p| net_bb(p.policy / 100.));
            let cards = card_names(&hand.cards);
            let seen = hand.share.is_some_and(|p| p > 0.);
            resp.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Inspect {cards}"))
            });
            ui.ctx().accesskit_node_builder(resp.id, |n| {
                let detail = if seen {
                    node.choices()
                        .zip(&hand.policy)
                        .map(|((action, child), p)| {
                            format!("{} {}", decision::name(action, node, child), frequency(*p))
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    "This combination does not reach this decision".into()
                };
                let rule = if hand.lock.is_some() {
                    " Strategy lock applies."
                } else {
                    ""
                };
                n.set_description(format!("Net {net} bb. {detail}.{rule}"));
            });
            let p = ui.painter();
            p.rect_filled(
                b,
                7,
                if resp.hovered() {
                    rgb(41, 54, 76)
                } else {
                    WELL
                },
            );
            let mid = b.center().y - 2.;
            if b.height() >= 41. {
                let h = (b.height() - 14.).min(34.);
                for (j, c) in hand.cards.iter().enumerate() {
                    card(
                        ui,
                        rect(b.left() + 6. + 27. * j as f32, mid - h * 0.5 - 1., 24., h),
                        *c,
                    );
                }
            } else {
                combo(ui, rect(b.left() + 2., mid - 12., 60., 24.), hand.cards);
            }
            let area = rect(b.left() + 63., mid - 11., b.width() - 68., 22.);
            let ink = if seen { TEXT } else { MUTED };
            if ui
                .painter()
                .layout_no_wrap(net.clone(), FontId::proportional(14.), ink)
                .size()
                .x
                < area.width()
            {
                right(ui, area.right_center(), &net, 14., ink);
            } else {
                deal::fit(ui, area, &net, 13., ink);
            }
            if seen {
                grid::stripe(
                    ui,
                    rect(b.left() + 5., b.bottom() - 6., b.width() - 10., 3.),
                    &hand.policy,
                    colors,
                );
            }
            if hand.lock.is_some() {
                outline(ui, b.shrink(2.), 6, GOLD);
            }
            if resp.has_focus() || resp.hovered() {
                outline(ui, b, 7, if resp.has_focus() { TEXT } else { BLUE });
            }
            if resp.clicked() {
                return View::Inspect(index);
            }
        }
        View::Stay
    }
}

fn colors(node: Node<'_>) -> Vec<Color32> {
    let palette = [
        GOLD,
        rgb(255, 150, 92),
        CORAL,
        rgb(239, 132, 189),
        rgb(190, 154, 251),
    ];
    let raises = node
        .choices()
        .filter(|(a, _)| matches!(a, Action::RaiseTo(_)))
        .count();
    let mut i = 0;
    node.choices()
        .map(|(a, _)| match a {
            Action::Check | Action::Call => MINT,
            Action::Fold => BLUE,
            Action::RaiseTo(_) => {
                let c = palette[i * (palette.len() - 1) / raises.saturating_sub(1).max(1)];
                i += 1;
                c
            }
        })
        .collect()
}
