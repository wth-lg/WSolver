mod list;
use super::*;

pub(super) struct View {
    all: [Vec<list::Group>; 4],
    page: usize,
    selected: usize,
}

impl View {
    pub fn new(d: &Draft) -> Self {
        let mut view = Self {
            all: list::classify(d),
            page: 0,
            selected: 0,
        };
        view.open(0);
        view
    }

    fn open(&mut self, i: usize) {
        self.page = i;
        self.selected = self.all[i]
            .iter()
            .position(|g| !g.ids.is_empty())
            .unwrap_or(0);
    }

    fn current(&self) -> &list::Group {
        &self.all[self.page][self.selected]
    }

    pub fn matches(&self, i: usize) -> bool {
        self.current().contains(i)
    }

    pub fn show(&mut self, d: &mut Draft, ui: &mut Ui, r: Rect) -> bool {
        let row = |offset, height| rect(r.left(), r.top() + offset, r.width(), height);
        heading(ui, row(0., 32.).left_center(), "Hand groups", 21., TEXT);
        let active = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        if button(ui, row(0., 34.).with_min_x(r.right() - 92.), "Done", None)
            || active && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return true;
        }
        d.undo_button(ui, rect(r.right() - 193., r.top(), 91., 34.), active);
        d.choose_weight(ui, r);
        let w = (r.width() - 18.) / 4.;
        for (i, name) in ["Made", "Pairs", "Draws", "Cards"].iter().enumerate() {
            let a = rect(r.left() + i as f32 * (w + 6.), r.top() + 128., w, 31.);
            let tab = hit(ui, a, ("hand group", i));
            let ink = nav_tab(ui, &tab, name, self.page == i);
            ui.painter()
                .text(a.center(), Align2::CENTER_CENTER, *name, bold(14.), ink);
            if tab.clicked() && self.page != i {
                self.open(i);
                ui.ctx().request_discard("Change hand category");
            }
        }
        let height = ((r.height() - 170. - 121.) / 5.).clamp(35., 56.);
        let width = (r.width() - 8.) * 0.5;
        let cards = self.page != 2 || d.board.len() < 5;
        if cards {
            for (i, g) in self.all[self.page].iter().enumerate() {
                let b = rect(
                    r.left() + (i % 2) as f32 * (width + 8.),
                    r.top() + 170. + (i / 2) as f32 * height,
                    width,
                    height - 5.,
                );
                let name = format!("{}   {}", g.name, g.ids.len());
                if g.ids.is_empty() {
                    ui.painter().rect_filled(b, 6, WELL);
                    ui.painter()
                        .text(b.center(), Align2::CENTER_CENTER, &name, bold(13.), MUTED);
                    readout(ui, b, ("unavailable", g.name), || {
                        format!("{} unavailable on this board", g.name)
                    });
                } else {
                    let on = i == self.selected;
                    let res = button_response(ui, b, &name, on.then_some(GOLD));
                    res.widget_info(|| {
                        WidgetInfo::selected(
                            Role::RadioButton,
                            true,
                            on,
                            format!("Select {}. {} hands", g.name, g.ids.len()),
                        )
                    });
                    ui.ctx()
                        .accesskit_node_builder(res.id, |n| n.set_selected(on));
                    if res.clicked() {
                        self.selected = i;
                        ui.ctx().request_discard("Highlight hands");
                    }
                }
            }
        }
        let g = self.current();
        if g.ids.is_empty() {
            let msg = if !cards {
                "All five cards are out. Try Draws on a flop or turn."
            } else {
                "No hands match these groups on this board. Try another tab."
            };
            let b = r.with_min_y(
                r.top()
                    + 170.
                    + if cards {
                        height * (self.all[self.page].len().div_ceil(2)) as f32 + 10.
                    } else {
                        10.
                    },
            );
            paragraph(ui, b, msg, MUTED);
            readout(ui, b, "no groups", || msg.into());
            return false;
        }
        let total = g
            .ids
            .iter()
            .map(|&id| f64::from(d.weights[id]))
            .sum::<f64>();
        let sub = weight::summary(total, g.ids.len(), "this group");
        let note = r.with_min_y(r.bottom() - 109.).with_max_y(r.bottom() - 48.);
        paragraph(ui, note, g.note, MUTED);
        label(ui, note.left_bottom() - vec2(0., 12.), &sub, 14., TEXT);
        readout(ui, note, "definition", || format!("{} {sub}", g.note));
        let name = format!("Set {} hands to {}%", g.ids.len(), d.brush);
        if button(
            ui,
            r.with_min_y(r.bottom() - 42.),
            &name,
            Some(if d.brush == 0 { CORAL } else { MINT }),
        ) {
            d.update(g.ids.iter().copied(), d.brush);
            ui.ctx().request_discard("Apply group");
        }
        false
    }
}
