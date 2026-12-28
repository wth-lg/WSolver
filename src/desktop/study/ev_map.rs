//! Compare two actions or price a temporary mix in the current Study report.
mod draft;
mod subset;
use super::*;
use chop_solver::cards::card_name;
use subset::Subset;
use wsolver::Stop;

pub(super) struct Map {
    pair: [usize; 2],
    selected: usize,
    subset: Option<Box<Subset>>,
    draft: Option<draft::Draft>,
}

impl Session {
    pub(super) fn show_ev_map(&mut self, ui: &Ui) {
        let Some(mut map) = self.ev_map.take() else {
            return;
        };
        let modal = Modal::new(Id::unique("study ev map"))
            .frame(Frame::new().fill(PANEL).inner_margin(20).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(195))
            .show(ui.ctx(), |ui| {
                (map.show(ui, self), ui.make_persistent_id("Try a play"))
            });
        if modal.inner.0 || modal.should_close() {
            if let Some(draft) = map.draft.take() {
                (map.pair, map.selected) = draft.original;
                self.ev_map = Some(map);
                ui.memory_mut(|m| m.request_focus(modal.inner.1));
                ui.ctx().request_discard("Return to EV map");
                return;
            }
            if let Some(group) = map.subset {
                self.breakdown = Some(group.origin);
            }
            ui.ctx().request_discard("Closed EV map");
        } else {
            self.ev_map = Some(map);
        }
    }
}

impl Map {
    pub(super) fn new(selected: usize) -> Self {
        Self {
            pair: [1, 0],
            selected,
            subset: None,
            draft: None,
        }
    }

    pub(super) fn for_group(node: &Decision, origin: breakdown::Breakdown) -> Self {
        let (name, ids, selected, first) = origin.comparison();
        let classes = subset::classes(node, ids);
        Self {
            pair: [first, usize::from(first == 0)],
            selected,
            subset: Some(Box::new(Subset {
                origin,
                name,
                classes,
                focus: true,
            })),
            draft: None,
        }
    }

    fn ids<'a>(&'a self, node: &'a Decision, class: usize) -> &'a [usize] {
        match &self.subset {
            Some(group) => &group.classes[class],
            None => &node.cells[class].indices,
        }
    }

    fn difference(&self, hand: &Hand) -> f64 {
        let [a, b] = self.pair;
        f64::from(hand.ev[a]) - f64::from(hand.ev[b])
    }

    fn means(&self, node: &Decision) -> [Option<f64>; 169] {
        std::array::from_fn(|i| {
            self.measure(node, self.ids(node, i).iter().copied())
                .map(|m| m.mean)
        })
    }

    fn show(&mut self, ui: &mut Ui, session: &mut Session) -> bool {
        let size = (ui.ctx().content_rect().size() - Vec2::splat(76.)).min(vec2(1140., 752.));
        let (_, r) = ui.allocate_space(size);
        let node = session.current();
        let grid = rect(
            r.left(),
            r.top() + 120.,
            r.width() * 0.55,
            r.height() - 167.,
        );
        let right_panel = r.with_min_x(grid.right() + 20.);
        let names: Vec<_> = node
            .actions
            .iter()
            .enumerate()
            .map(|(i, a)| action(a, i).0)
            .collect();
        header(ui, r, right_panel.left(), session, self.draft.is_some());
        if let Some(mut draft) = self.draft.take() {
            let back = draft.show(ui, r, self, session, &names);
            self.draft = Some(draft);
            return back;
        }
        let (back, width) = if let Some(group) = &mut self.subset {
            if group.focus && ui.memory(|m| m.top_modal_layer() == Some(ui.layer_id())) {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to group")));
                group.focus = false;
            }
            ("Back to group", 133.)
        } else {
            ("Close", 82.)
        };
        let close = rect(r.right() - width, r.top() + 5., width, 36.);
        if button(ui, close, back, None) && !practice::repeating(ui) {
            return true;
        }

        self.choose(
            ui,
            rect(r.left(), r.top() + 66., r.width(), 36.),
            &names,
            ["+", "−"],
        );
        let pair = self.pair.map(|i| names[i].as_str());
        let grid = if let Some(group) = &self.subset {
            let band = rect(r.left(), r.top() + 114., r.width(), 62.);
            let stats = self.measure(node, group.classes.iter().flatten().copied());
            if group.summary(ui, band, node, self.pair[0], pair, stats) {
                self.subset = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Swap")));
                ui.ctx().request_discard("Show all live hands");
                return false;
            }
            if stats.is_none() {
                return false;
            }
            grid.with_min_y(band.bottom() + 12.)
        } else {
            grid
        };
        let edit = rect(grid.right() - 122., grid.bottom() + 9., 122., 38.);
        if button(ui, edit, "Try a play", None) && !practice::repeating(ui) {
            self.draft = Some(draft::Draft::new(self, node));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to map")));
            ui.ctx().request_discard("Try a play");
            return false;
        }
        let means = self.means(node);
        self.navigate(ui, node);
        self.grid(ui, grid, node, &means, Some(pair));
        let index = node.hands[self.selected].cell();
        let detail = right_panel.with_min_y(grid.top());
        let group = self.ids(node, index);
        let title = format!("{}   ·   {}", class(index), count(group.len()));
        let mean = means[index].unwrap();
        let (scope, top, bottom) = if self.subset.is_some() {
            ("Class mean", 55., 116.)
        } else {
            ("Mean", 69., 122.)
        };
        let value = format!("{scope}  {} bb", signed(mean, 3));
        heading(ui, detail.min + vec2(0., 13.), title, 19., TEXT);
        ui.painter().text(
            detail.right_top() + vec2(0., 13.),
            Align2::RIGHT_CENTER,
            &value,
            fit(ui, &value, 19., detail.width() - 190.),
            ink(mean),
        );
        let [first, second] = pair;
        let caption = format!("{first} minus {second}   ·   Expected value in bb");
        ui.painter().text(
            detail.min + vec2(0., 41.),
            Align2::LEFT_CENTER,
            &caption,
            fit(ui, &caption, 14., detail.width()),
            MUTED,
        );
        let rows = detail
            .with_min_y(grid.top() + top)
            .with_max_y(r.bottom() - bottom);
        if let Some(selected) = self.rows(ui, rows, node, group, pair) {
            self.selected = selected;
            ui.ctx().request_discard("Selected combo");
        }
        if self.footer(ui, detail, node, pair) {
            self.subset = None;
            session.selected = self.selected;
            return true;
        }
        false
    }

    fn footer(&self, ui: &Ui, r: Rect, node: &Decision, [first, second]: [&str; 2]) -> bool {
        let p = r.left_bottom();
        paragraph(
            ui,
            r.with_min_y(r.bottom() - 113.),
            if self.subset.is_some() {
                "Means use deal %. Within group shows how often these hands take the first action. Share is their part of all such plays with EVs."
            } else {
                "Means use deal % after betting and card removal. Hands can favor opposite sides. Blank cells lack EVs. Only this pair is compared."
            },
            MUTED,
        );
        let hand = &node.hands[self.selected];
        let delta = self.difference(hand);
        for (i, c) in hand.cards.into_iter().enumerate() {
            card(ui, rect(p.x + 40. * i as f32, p.y - 52., 34., 48.), c);
        }
        let lead = if delta == 0. {
            "Equal EV".into()
        } else {
            let name = if delta > 0. { first } else { second };
            format!("{name} ahead")
        };
        let amount = if delta != 0. && delta.abs() < 0.0005 {
            "Less than 0.001 bb".into()
        } else {
            format!("{} bb", ev_text(delta.abs()))
        };
        ui.painter().text(
            p + vec2(85., -37.),
            Align2::LEFT_CENTER,
            &lead,
            fit(ui, &lead, 15., r.width() - 243.),
            ink(delta),
        );
        label(ui, p + vec2(85., -15.), amount, 14., TEXT);
        let show = rect(r.right() - 148., r.bottom() - 47., 148., 40.);
        button(ui, show, "Show in Study", Some(MINT))
    }

    fn navigate(&mut self, ui: &Ui, node: &Decision) {
        let key = |k| selection_key(ui, k);
        let index = node.hands[self.selected].cell();
        let first = |i| self.ids(node, i).first().copied();
        if key(Key::ArrowUp) {
            if let Some(id) = (0..index).rev().find_map(first) {
                self.selected = id;
            }
        } else if key(Key::ArrowDown) {
            if let Some(id) = (index + 1..node.cells.len()).find_map(first) {
                self.selected = id;
            }
        } else {
            let ids = self.ids(node, index);
            let pos = ids.iter().position(|&i| i == self.selected).unwrap();
            if key(Key::ArrowLeft) {
                self.selected = ids[pos.saturating_sub(1)];
            } else if key(Key::ArrowRight) {
                self.selected = ids[(pos + 1).min(ids.len() - 1)];
            }
        }
    }

    fn choose(&mut self, ui: &Ui, r: Rect, names: &[String], [a, b]: [&str; 2]) {
        if button(
            ui,
            Rect::from_center_size(r.center(), vec2(72., 36.)),
            "Swap",
            None,
        ) && !practice::repeating(ui)
        {
            self.pair.swap(0, 1);
        }
        for (side, x, mark, color) in [(0, r.left(), a, MINT), (1, r.center().x + 48., b, GOLD)] {
            heading(ui, pos2(x, r.center().y), mark, 22., color);
            let step = (r.width() / 2. - 48. - 18.) / names.len() as f32;
            for (i, name) in names.iter().enumerate() {
                let slot = rect(x + 24. + i as f32 * step, r.top(), step - 6., r.height());
                let response = hit(ui, slot, ("ev action", side, i));
                let active = self.pair[side] == i;
                response.widget_info(|| {
                    WidgetInfo::selected(Role::Tab, true, active, format!("{mark} {name}"))
                });
                ui.painter()
                    .rect_filled(slot, 8, if active { color } else { WELL });
                outline(
                    ui,
                    slot,
                    8,
                    if response.has_focus() || response.hovered() {
                        TEXT
                    } else {
                        LINE
                    },
                );
                ui.painter().text(
                    slot.center(),
                    Align2::CENTER_CENTER,
                    name,
                    fit(ui, name, 15., slot.width() - 8.),
                    if active { INK } else { TEXT },
                );
                if response.clicked() && !active {
                    if self.pair[1 - side] == i {
                        self.pair.swap(0, 1);
                    } else {
                        self.pair[side] = i;
                    }
                    ui.ctx().request_discard("Changed EV comparison");
                }
            }
        }
    }

    fn grid(
        &mut self,
        ui: &Ui,
        r: Rect,
        node: &Decision,
        means: &[Option<f64>],
        pair: Option<[&str; 2]>,
    ) {
        let p = ui.painter();
        let caption = match pair {
            Some([first, second]) => format!("{first} minus {second}"),
            None => "EV change from model".into(),
        };
        let peak = means.iter().flatten().map(|v| v.abs()).fold(0.1, f64::max);
        let step = (r.size() + Vec2::splat(3.)) / 13.;
        let font = (step.y * 0.37).clamp(11.5, 15.);
        for (i, &mean) in means.iter().enumerate() {
            let min = r.min + vec2((i % 13) as f32 * step.x, (i / 13) as f32 * step.y);
            let tile = Rect::from_min_size(min, step - Vec2::splat(3.));
            let name = class(i);
            let Some(v) = mean else {
                p.rect_filled(tile, 4, WELL);
                p.text(
                    tile.center(),
                    Align2::CENTER_CENTER,
                    name,
                    bold(font),
                    rgb(114, 130, 152),
                );
                continue;
            };
            p.rect_filled(tile, 4, shade(v / peak));
            let response = hit(ui, tile, ("ev class", i));
            let delta = signed(v, 2);
            let shift = if pair.is_none() && v == 0. {
                Vec2::ZERO
            } else {
                vec2(0., tile.height() * 0.23)
            };
            p.text(
                tile.center() - shift,
                Align2::CENTER_CENTER,
                &name,
                bold(font),
                TEXT,
            );
            if shift != Vec2::ZERO {
                p.text(
                    tile.center() + shift,
                    Align2::CENTER_CENTER,
                    &delta,
                    fit(ui, &delta, font, tile.width() - 3.),
                    ink(v),
                );
            }
            if response.clicked() {
                self.selected = self.ids(node, i)[0];
                ui.ctx().request_discard("Selected class");
            }
            let active = node.hands[self.selected].cell() == i;
            response.widget_info(|| {
                let text = if pair.is_some() {
                    format!("{name} {delta} bb")
                } else {
                    format!("{name} {caption} {delta} bb")
                };
                WidgetInfo::selected(Role::Button, true, active, text)
            });
            if active || response.hovered() || response.has_focus() {
                outline(ui, tile.expand(1.), 5, TEXT);
            }
            response.on_hover_text(format!("{name}   ·   {} bb\n{caption}", signed(v, 3)));
        }
        let (r, [first, second]) = match pair {
            Some(pair) => (r.with_max_x(r.right() - 138.), pair),
            None => (r, ["Higher EV", "Lower EV"]),
        };
        let y = r.bottom() + 10.;
        for i in 0..100 {
            let w = r.width() / 100.;
            p.rect_filled(
                rect(r.left() + i as f32 * w, y, w + 0.5, 7.),
                0,
                shade(i as f64 / 49.5 - 1.),
            );
        }
        label(
            ui,
            pos2(r.left(), y + 23.),
            format!("−{peak:.2}   {second}"),
            14.,
            GOLD,
        );
        p.text(
            pos2(r.center().x, y + 23.),
            Align2::CENTER_CENTER,
            "0  ·  Tie",
            bold(13.),
            TEXT,
        );
        right(
            ui,
            pos2(r.right(), y + 23.),
            format!("{first}   +{peak:.2}"),
            14.,
            MINT,
        );
    }

    fn rows(
        &self,
        ui: &Ui,
        r: Rect,
        node: &Decision,
        ids: &[usize],
        [first, second]: [&str; 2],
    ) -> Option<usize> {
        let mut selected = None;
        let edge = |i: usize| r.left() + r.width() * [0.16, 0.35, 0.56, 0.77, 1.][i] - 6.;
        let text = |col: usize, y: f32, s: &str, color: Color32| {
            let w = edge(col) - edge(col - 1) - 4.;
            ui.painter().text(
                pos2(edge(col), y),
                Align2::RIGHT_CENTER,
                s,
                fit(ui, s, 14., w),
                color,
            );
        };
        label(ui, r.min + vec2(8., 10.), "Hand", 13., MUTED);
        for (i, name) in ["Deal %", first, second, "Diff"].iter().enumerate() {
            text(i + 1, r.top() + 10., name, MUTED);
        }
        let step = ((r.height() - 26.) / ids.len() as f32).min(40.);
        for (row, &id) in ids.iter().enumerate() {
            let hand = &node.hands[id];
            let tile = rect(
                r.left(),
                r.top() + 26. + row as f32 * step,
                r.width(),
                step - 2.,
            );
            let response = hit(ui, tile, ("ev hand", id));
            if response.clicked() {
                selected = Some(id);
            }
            let active = self.selected == id;
            response.widget_info(|| {
                let cards = hand.cards.map(card_name).concat();
                let title = if self.subset.is_some() {
                    format!(
                        "{}. Deal share {}. {first} {} bb. {second} {} bb. Difference {} bb.",
                        cards,
                        share(hand.deal_share),
                        ev_text(hand.ev[self.pair[0]]),
                        ev_text(hand.ev[self.pair[1]]),
                        signed(self.difference(hand), 3)
                    )
                } else {
                    cards
                };
                WidgetInfo::selected(Role::Button, true, active, title)
            });
            ui.painter()
                .rect_filled(tile, 5, if active { rgb(33, 57, 72) } else { WELL });
            if active || response.hovered() || response.has_focus() {
                outline(ui, tile, 5, if active { MINT } else { TEXT });
            }
            combo(ui, tile.with_max_x(edge(0) + 6.), hand.cards);
            let y = tile.center().y;
            text(1, y, &share(hand.deal_share), TEXT);
            for (i, &a) in self.pair.iter().enumerate() {
                text(i + 2, y, &ev_text(hand.ev[a]), TEXT);
            }
            let v = self.difference(hand);
            text(4, y, &signed(v, 3), ink(v));
        }
        selected
    }
}

fn header(ui: &Ui, r: Rect, left: f32, session: &Session, editing: bool) {
    let node = session.current();
    let study = &session.study;
    let y = r.top();
    let context = format!("{}   ·   Pot {} bb", node.position, display_chips(node.pot));
    if editing {
        heading(ui, r.min + vec2(0., 13.), "Try a play", 20., TEXT);
    } else {
        heading(ui, r.min + vec2(0., 13.), "EV map", 24., TEXT);
    }
    label(
        ui,
        r.min + vec2(103., 15.),
        "Up/down class   ·   Left/right hand",
        13.,
        MUTED,
    );
    label(ui, r.min + vec2(0., 41.), context, 14., MUTED);
    for (i, &c) in study.board.iter().enumerate() {
        card(ui, rect(left - 212. + i as f32 * 40., y, 33., 47.), c);
    }
    let met = study.stopped == Stop::Target
        && study.gap <= f64::from(study.solved.tree().spot().target_exploitability);
    let (status, ink) = if met {
        ("Target met", MINT)
    } else {
        ("Provisional · Target missed", GOLD)
    };
    heading(ui, pos2(left, y + 13.), status, 15., ink);
    let (coverage, color) = if node.missing_ev > 0. {
        let missing = share(node.missing_ev);
        (format!("Partial · {missing} of deals lack EVs"), GOLD)
    } else {
        (format!("{} with EVs", count(node.hands.len())), MUTED)
    };
    label(ui, pos2(left, y + 40.), &coverage, 14., color);
    readout(ui, rect(left, y, 255., 54.), "EV coverage", || {
        format!("{status}. {coverage}.")
    });
}

fn count(n: usize) -> String {
    if n == 1 {
        "1 combo".into()
    } else {
        format!("{n} combos")
    }
}

fn share(v: f64) -> String {
    if v > 0. && v < 0.0001 {
        "<0.01%".into()
    } else if v > 0.9999 && v < 1. {
        ">99.99%".into()
    } else {
        format!("{:.2}%", v * 100.)
    }
}

fn signed(v: f64, digits: usize) -> String {
    if v == 0. {
        return "0".into();
    }
    let sign = if v < 0. { "−" } else { "+" };
    let magnitude = v.abs();
    if magnitude < 0.0005 {
        format!("{sign}<.001")
    } else if magnitude < 0.005 {
        format!("{sign}{magnitude:.3}")
    } else {
        format!("{sign}{magnitude:.digits$}")
    }
}

fn ink(v: f64) -> Color32 {
    if v > 0. {
        MINT
    } else if v < 0. {
        GOLD
    } else {
        TEXT
    }
}

fn shade(v: f64) -> Color32 {
    rgb(50, 61, 80).lerp_to_gamma(
        if v > 0. {
            rgb(16, 90, 78)
        } else {
            rgb(104, 61, 31)
        },
        v.abs() as f32,
    )
}
