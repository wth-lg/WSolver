//! Only the map owns these edits. A class change writes its visible hand IDs.
use super::*;

#[derive(Clone, Copy, PartialEq)]
struct Mix {
    pair: [usize; 2],
    percent: u8,
}

impl Mix {
    fn weight(self, action: usize) -> f64 {
        let [a, b] = self.pair;
        if action == a {
            f64::from(self.percent) / 100.
        } else if action == b {
            f64::from(100 - self.percent) / 100.
        } else {
            0.
        }
    }
}

pub(super) struct Draft {
    pub original: ([usize; 2], usize),
    single: bool,
    plays: Vec<Option<Mix>>,
    undo: Option<Vec<Option<Mix>>>,
}

#[derive(Clone, Copy, Default)]
struct Cost {
    deals: f64,
    model: f64,
    draft: f64,
}

impl Cost {
    fn average(self, loss: f64) -> String {
        let value = loss / self.deals;
        if value > 0. && value < 0.0005 {
            "<0.001".into()
        } else {
            ev_text(value)
        }
    }

    fn change(self) -> f64 {
        (self.draft - self.model) / self.deals
    }
}

impl Draft {
    pub fn new(map: &Map, node: &Decision) -> Self {
        Self {
            original: (map.pair, map.selected),
            single: false,
            plays: vec![None; node.hands.len()],
            undo: None,
        }
    }

    // Decision contains only positive compatible deals with complete prices.
    fn costs(&self, map: &Map, node: &Decision) -> ([Option<f64>; 169], Cost, Cost) {
        let mut total = Cost::default();
        let mut selected = Cost::default();
        let class = node.hands[map.selected].cell();
        let changes = std::array::from_fn(|i| {
            let mut cost = Cost::default();
            for &id in map.ids(node, i) {
                let h = &node.hands[id];
                let best = f64::from(h.best_ev());
                cost.deals += h.deal_share;
                for (a, (&price, &freq)) in h.ev.iter().zip(&h.frequency).enumerate() {
                    let loss = h.deal_share * (best - f64::from(price));
                    let model = f64::from(freq);
                    cost.model += loss * model;
                    cost.draft += loss * self.plays[id].map_or(model, |mix| mix.weight(a));
                }
            }
            total.deals += cost.deals;
            total.model += cost.model;
            total.draft += cost.draft;
            if i == class {
                selected = cost;
            }
            (cost.deals > 0.).then(|| -cost.change())
        });
        (changes, selected, total)
    }

    fn apply(&mut self, ids: &[usize], play: Option<Mix>) {
        if ids.iter().any(|&i| self.plays[i] != play) {
            self.undo = Some(self.plays.clone());
            for &id in ids {
                self.plays[id] = play;
            }
        }
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        map: &mut Map,
        session: &Session,
        names: &[String],
    ) -> bool {
        let node = session.current();
        let at = |x, y, w, h| rect(r.left() + x, r.top() + y, w, h);
        if button(ui, at(r.width() - 132., 5., 132., 36.), "Back to map", None)
            && !practice::repeating(ui)
        {
            return true;
        }
        let w = r.width() * 0.55;
        let line = std::iter::once(["Flop", "Turn", "River"][session.study.board.len() - 3])
            .chain(node.path.iter().map(|(_, step)| step.as_str()))
            .collect::<Vec<_>>()
            .join("  ·  ");
        let end = "Back or Esc clears edits. Study stays unchanged.";
        ui.painter().text(
            r.min + vec2(0., 74.),
            Align2::LEFT_CENTER,
            &line,
            fit(ui, &line, 15., w),
            TEXT,
        );
        label(ui, r.min + vec2(w + 20., 74.), end, 14., MUTED);
        readout(ui, at(0., 56., r.width(), 35.), "draft line", || {
            format!(
                "Try a play. {}. {}. {line}. {} to act. {end}",
                card_names(&session.study.board),
                node.amounts(),
                node.position
            )
        });
        map.choose(ui, at(0., 98., r.width(), 36.), names, ["A", "B"]);
        map.navigate(ui, node);
        let side = at(w + 20., 148., r.width() - w - 20., r.height() - 148.);
        self.editor(ui, side, map, node, names);

        let (changes, selected, total) = self.costs(map, node);
        let scope = map
            .subset
            .as_ref()
            .map_or("Hands with EVs", |s| s.name.as_str());
        let title = format!("EV change from model (bb)   ·   {scope}");
        ui.painter().text(
            r.min + vec2(0., 159.),
            Align2::LEFT_CENTER,
            &title,
            fit(ui, &title, 16., w),
            TEXT,
        );
        map.grid(ui, at(0., 180., w, r.height() - 282.), node, &changes, None);
        let help = "EV is expected value in big blinds (bb). Cost is the EV lost against each hand’s best action. Lower cost is better. Prices and deal shares stay fixed.";
        let note = at(0., r.height() - 55., w, 55.);
        paragraph(ui, note, help, MUTED);
        readout(ui, note, "draft scope", || format!("{title}. {help}"));
        let class = class(node.hands[map.selected].cell());
        totals(
            ui,
            side.with_min_y(side.bottom() - 153.),
            &class,
            selected,
            if map.subset.is_some() {
                "Group"
            } else {
                "Priced"
            },
            total,
        );
        false
    }

    fn editor(&mut self, ui: &Ui, r: Rect, map: &mut Map, node: &Decision, names: &[String]) {
        let at = |x, y, w, h| rect(r.left() + x, r.top() + y, w, h);
        let w = r.width();
        let index = node.hands[map.selected].cell();
        let ids = map.ids(node, index);
        let pos = ids.iter().position(|&i| i == map.selected).unwrap();
        if ids.len() > 1
            && button(ui, at(w - 112., 4., 112., 36.), "Next hand", None)
            && !practice::repeating(ui)
        {
            map.selected = ids[(pos + 1) % ids.len()];
            ui.ctx().request_discard("Next hand");
            return;
        }
        let h = &node.hands[map.selected];
        let name = class(index);
        for (i, c) in h.cards.into_iter().enumerate() {
            card(ui, at(i as f32 * 39., 0., 33., 47.), c);
        }
        let title = format!("{name}   ·   Hand {} of {}", pos + 1, ids.len());
        let detail = format!(
            "{} of deals   ·   {}",
            share(h.deal_share),
            if self.plays[map.selected].is_some() {
                "Edited"
            } else {
                "Model"
            }
        );
        heading(ui, r.min + vec2(84., 12.), &title, 16., TEXT);
        label(ui, r.min + vec2(84., 35.), &detail, 14., MUTED);
        readout(ui, at(0., 0., w - 116., 48.), "draft cards", || {
            format!("{title}. {}. {detail}.", card_names(&h.cards))
        });

        let y = (r.height() - 271.).min(285.);
        let step = (w + 6.) / 3.;
        for (i, title) in ["Edit class", "Edit hand"].into_iter().enumerate() {
            let active = self.single == (i == 1);
            let response = button_response(
                ui,
                at(i as f32 * step, y, step - 6., 34.),
                title,
                active.then_some(MINT),
            );
            response.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, title));
            if response.clicked() {
                self.single = i == 1;
            }
        }
        let scope = if self.single {
            std::slice::from_ref(&map.selected)
        } else {
            ids
        };
        let reset = if self.single {
            "Reset hand"
        } else {
            "Reset class"
        };
        if button(ui, at(2. * step, y, step - 6., 34.), reset, None) {
            self.apply(scope, None);
        }
        let [a, b] = map.pair.map(|i| names[i].as_str());
        let target = if self.single {
            h.cards.map(card_name).concat()
        } else {
            count(ids.len())
        };
        let prompt = format!("Set {target}   ·   A  {a}   /   B  {b}");
        ui.painter().text(
            r.min + vec2(0., y + 52.),
            Align2::LEFT_CENTER,
            &prompt,
            fit(ui, &prompt, 15., w),
            TEXT,
        );
        let step = (w + 5.) / 5.;
        for (i, label) in ["100% A", "75 / 25", "50 / 50", "25 / 75", "100% B"]
            .iter()
            .enumerate()
        {
            let percent = 100 - i as u8 * 25;
            let response = button_response(
                ui,
                at(i as f32 * step, y + 68., step - 5., 35.),
                label,
                None,
            );
            response.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("Set {target} to {a} {percent}%, {b} {}%", 100 - percent),
                )
            });
            if response.clicked() && !practice::repeating(ui) {
                self.apply(
                    scope,
                    Some(Mix {
                        pair: map.pair,
                        percent,
                    }),
                );
            }
        }
        let bottom = r.height() - 36.;
        if self.undo.is_some()
            && button(ui, at(w - 216., bottom, 96., 36.), "Undo", None)
            && !practice::repeating(ui)
        {
            self.plays = self.undo.take().unwrap();
        }
        let edited = self.plays.iter().flatten().count();
        if edited > 0 && button(ui, at(w - 110., bottom, 110., 36.), "Reset all", None) {
            self.undo = Some(self.plays.clone());
            self.plays.fill(None);
            ui.ctx().request_discard("Reset draft");
        }
        let status = if edited == 0 {
            "Using model mix".into()
        } else {
            format!("{} edited", count(edited))
        };
        label(ui, r.min + vec2(0., bottom + 18.), &status, 14., MUTED);
        readout(ui, at(0., bottom, w - 220., 36.), "edited hands", || {
            status.clone()
        });
        let row = ((y - 83.) / names.len() as f32).min(34.);
        let table = at(0., 55., w, y - 60.);
        line(
            ui,
            table,
            10.,
            ["Action", "EV (bb)", "Model", "Draft"],
            MUTED,
        );
        for (i, name) in names.iter().enumerate() {
            let model = f64::from(h.frequency[i]);
            let draft = self.plays[map.selected].map_or(model, |mix| mix.weight(i));
            line(
                ui,
                table,
                32. + i as f32 * row,
                [
                    name,
                    &signed(f64::from(h.ev[i]), 3),
                    &share(model),
                    &share(draft),
                ],
                if draft == model { TEXT } else { MINT },
            );
        }
        let end = 98. + (names.len() - 1) as f32 * row;
        if ids.len() > 1 && y - end >= 43. {
            let other = &node.hands[ids[(pos + 1) % ids.len()]];
            let strip = at(0., (end + y) / 2. - 17., w, 34.);
            ui.painter().rect_filled(strip, 7, WELL);
            let title = format!("Next in {name}");
            label(ui, strip.left_center() + vec2(10., 0.), &title, 14., MUTED);
            combo(
                ui,
                strip.with_min_x(r.left() + 98.).with_max_x(r.left() + 152.),
                other.cards,
            );
            let [first, second] = map.pair.map(|i| signed(f64::from(other.ev[i]), 3));
            let prices = format!("A  {first}    ·    B  {second} bb");
            ui.painter().text(
                strip.right_center() - vec2(10., 0.),
                Align2::RIGHT_CENTER,
                &prices,
                fit(ui, &prices, 14., w - 170.),
                TEXT,
            );
            readout(ui, strip, "next prices", || {
                format!(
                    "{title}. {}. {a} {first} bb. {b} {second} bb.",
                    card_names(&other.cards)
                )
            });
        }
    }
}

fn totals(ui: &Ui, r: Rect, name: &str, selected: Cost, scope: &str, total: Cost) {
    line(ui, r, 10., ["Cost (bb)", "Model", "Draft", "Change"], MUTED);
    for (y, title, price) in [(33., name, selected), (56., scope, total)] {
        if price.deals > 0. {
            line(
                ui,
                r,
                y,
                [
                    &format!("{title} · {}", share(price.deals)),
                    &price.average(price.model),
                    &price.average(price.draft),
                    &signed(price.change(), 3),
                ],
                TEXT,
            );
        }
    }
    let note = "Weighted within each row. % shows share of all deals.";
    label(ui, r.min + vec2(0., 83.), note, 14., MUTED);
    readout(
        ui,
        r.with_min_y(r.top() + 72.).with_max_y(r.top() + 98.),
        "cost weighting",
        || note.into(),
    );
}

fn line(ui: &Ui, r: Rect, y: f32, fields: [&str; 4], ink: Color32) {
    let row = rect(r.left(), r.top() + y - 10., r.width(), 20.);
    for (i, text) in fields.iter().enumerate() {
        let x = [0., 0.535, 0.76, 1.][i] * r.width();
        let align = if i == 0 {
            Align2::LEFT_CENTER
        } else {
            Align2::RIGHT_CENTER
        };
        let width = if i == 0 { 0.315 } else { 0.21 };
        ui.painter().text(
            row.left_center() + vec2(x, 0.),
            align,
            *text,
            fit(ui, text, 14., width * r.width()),
            if i == 3 {
                ink
            } else if ink == MINT {
                TEXT
            } else {
                ink
            },
        );
    }
    readout(ui, row, ("draft row", row.center().y.to_bits()), || {
        fields.join(". ")
    });
}
