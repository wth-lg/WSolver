//! Condition a single frozen action on two possible hands in the other seat.
use super::*;
use chop_solver::cards::{parse_card, rank};
use wsolver::navigation::{
    Kind,
    distribution::{BlockerGroup, PinnedAction},
};

struct ResultView {
    hands: [PinnedAction; 2],
    change: f64,
    groups: Vec<BlockerGroup>,
}

pub(super) struct Pair {
    text: [String; 2],
    example: [String; 2],
    column: usize,
    answer: Option<Result<ResultView, String>>,
    row: usize,
    focus: bool,
}

fn parse(value: &str) -> Result<[Card; 2], String> {
    let s: String = value.chars().filter(|c| !c.is_whitespace()).collect();
    if !s.is_ascii() || s.len() != 4 {
        return Err("Enter a rank and suit for each card.".into());
    }
    let cards = [parse_card(&s[..2])?, parse_card(&s[2..])?];
    if cards[0] == cards[1] {
        return Err("Use two different cards.".into());
    }
    Ok(cards)
}

fn change(pp: f64) -> String {
    if pp == 0. {
        "0.00 pp".into()
    } else if pp.abs() < 0.005 {
        format!("{} <0.01 pp", if pp < 0. { "Down" } else { "Up" })
    } else {
        format!("{pp:+.2} pp")
    }
}

fn tint(pp: f64) -> Color32 {
    if pp > 0. {
        MINT
    } else if pp < 0. {
        GOLD
    } else {
        MUTED
    }
}

impl Pair {
    pub(super) fn new(view: &Comparison, node: &Decision) -> Self {
        let waiting = &view.hands[1 - view.actor];
        let a = if view.focus.seat == view.actor {
            0
        } else {
            view.focus.index
        };
        let h = waiting[a].combo;
        // Prefer changing just a suit while keeping both ranks.
        let b = (0..waiting.len())
            .filter(|&j| j != a)
            .min_by_key(|&j| {
                let k = waiting[j].combo;
                (h.cards.map(rank) != k.cards.map(rank), !h.overlaps(&k))
            })
            .unwrap_or(a);
        let example = [a, b].map(|i| waiting[i].name.clone());
        Self {
            text: example.clone(),
            example,
            column: node
                .actions
                .iter()
                .position(|a| matches!(a.kind, Kind::Bet | Kind::Raise | Kind::AllIn | Kind::Call))
                .unwrap_or(0),
            answer: None,
            row: 0,
            focus: true,
        }
    }

    fn measure(
        &self,
        study: &Study,
        index: usize,
        waiting: &[Holding],
    ) -> Result<ResultView, String> {
        let d = &study.solved.tree().decisions()[index];
        let read = |i: usize| {
            let which = ["A", "B"][i];
            let h = parse(&self.text[i]).map_err(|e| format!("Hand {which}   ·   {e}"))?;
            if h.iter().any(|c| study.board.contains(c)) {
                return Err(format!(
                    "Hand {which} includes a board card. Choose an unused card."
                ));
            }
            Ok(h)
        };
        let pins = [read(0)?, read(1)?];
        let r = study
            .solved
            .compare_blockers(index, &d.choices[self.column].key, pins)
            .map_err(|why| {
                for (i, [a, b]) in pins.into_iter().enumerate() {
                    if !waiting.iter().any(|h| h.combo.holds(a) && h.combo.holds(b)) {
                        return format!(
                            "Hand {} is outside the {} range on this line.",
                            ["A", "B"][i],
                            SEAT[1 - d.player]
                        );
                    }
                }
                why
            })?;
        let mut groups = r.groups;
        groups.sort_by(|a, b| b.delta_pp.abs().total_cmp(&a.delta_pp.abs()));
        Ok(ResultView {
            hands: r.totals,
            change: r.delta_pp,
            groups,
        })
    }

    fn actions(&mut self, ui: &mut Ui, r: Rect, node: &Decision, actor: usize) -> String {
        heading(
            ui,
            r.min + vec2(0., 94.),
            format!("{} action", SEAT[actor]),
            16.,
            TEXT,
        );
        let mut titles = Vec::new();
        for (i, a) in node.actions.iter().enumerate() {
            let mut name = action(a, i).0;
            if a.amount > 0. && !matches!(a.kind, Kind::Fold | Kind::Check) {
                name.push_str(" bb");
            }
            titles.push(name);
        }
        let w = ((r.width() - 130.) / titles.len() as f32).min(139.);
        if w >= 108. {
            for (i, name) in titles.iter().enumerate() {
                if button(
                    ui,
                    rect(r.left() + 130. + w * i as f32, r.top() + 78., w - 6., 32.),
                    name,
                    (i == self.column).then_some(BLUE),
                ) {
                    self.column = i;
                }
            }
        } else {
            let mut inner = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(130., 78.))));
            ComboBox::from_id_salt("blocker action")
                .width(236.)
                .show_index(&mut inner, &mut self.column, titles.len(), |i| &titles[i]);
        }
        if titles.len() <= 3 || w < 108. {
            right(
                ui,
                r.right_top() + vec2(0., 94.),
                format!(
                    "Compare two {} hands. Try {} in A.",
                    SEAT[1 - actor],
                    self.example[0]
                ),
                14.,
                MUTED,
            );
        }
        titles.swap_remove(self.column)
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        index: usize,
        waiting: &[Holding],
    ) -> bool {
        if !Popup::is_any_open(ui.ctx())
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return true;
        }
        let p = r.min;
        let d = &study.solved.tree().decisions()[index];
        let seat = SEAT[1 - d.player];
        let old = self.column;
        let title = self.actions(ui, r, &study.decisions[index], d.player);
        let mut dirty = old != self.column;
        let cards = [0., 411.].map(|dx| rect(p.x + dx, p.y + 122., 330., 82.));
        for (i, b) in cards.iter().enumerate() {
            ui.painter().rect_filled(*b, 10, WELL);
            let name = format!("{}  ·  {seat}", ["A", "B"][i]);
            let area = rect(b.left() + 12., b.top() + 32., 87., 35.);
            label(ui, b.min + vec2(12., 17.), &name, 14., MUTED);
            let field = ui.put(
                area,
                TextEdit::singleline(&mut self.text[i])
                    .id_salt(("blocked", i))
                    .font(FontId::proportional(16.))
                    .char_limit(16)
                    .hint_text(self.example[i].as_str())
                    .align(Align2::LEFT_CENTER),
            );
            ui.ctx()
                .accesskit_node_builder(field.id, |n| n.set_label(format!("Hand {name}")));
            if self.focus
                && i == 0
                && !ui.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space))
            {
                field.request_focus();
                self.focus = false;
            }
            dirty |= field.changed();
            if field.changed() && !self.text[i].is_ascii() {
                let s = self.text[i]
                    .replace(['\u{fe0f}', '\u{fe0e}'], "")
                    .replace('♣', "c")
                    .replace('♦', "d")
                    .replace('♥', "h")
                    .replace('♠', "s");
                if s != self.text[i] {
                    self.text[i] = s;
                    ui.ctx().request_discard("Show typed suits as letters");
                }
            }
        }
        if button(ui, rect(p.x + 338., p.y + 146., 65., 34.), "Swap", None) {
            self.text.swap(0, 1);
            dirty = true;
            ui.ctx().request_discard("Swapped hands");
        }
        if dirty || self.answer.is_none() {
            self.answer = Some(self.measure(study, index, waiting));
            self.row = 0;
        }
        let report = match self.answer.as_ref().unwrap() {
            Ok(report) => report,
            Err(why) => {
                let message = format!("Cannot compare yet   ·   {why}");
                paragraph(ui, r.with_min_y(p.y + 235.), &message, GOLD);
                label(
                    ui,
                    p + vec2(0., 310.),
                    format!(
                        "Enter two possible {seat} hands in this range. Use c for clubs, d for diamonds, h for hearts and s for spades."
                    ),
                    15.,
                    MUTED,
                );
                readout(
                    ui,
                    rect(p.x, p.y + 230., r.width(), 64.),
                    "blocker error",
                    || message.clone(),
                );
                if button(
                    ui,
                    rect(p.x, p.y + 344., 180., 36.),
                    "Restore examples",
                    Some(BLUE),
                ) {
                    self.text.clone_from(&self.example);
                    self.answer = None;
                    self.focus = true;
                    ui.ctx().request_discard("Restored blocker examples");
                }
                return false;
            }
        };
        for (i, (b, h)) in cards.iter().zip(report.hands).enumerate() {
            for (j, c) in h.cards.into_iter().enumerate() {
                card(
                    ui,
                    rect(b.left() + 111. + j as f32 * 43., b.top() + 14., 39., 54.),
                    c,
                );
            }
            right(
                ui,
                b.right_top() + vec2(-14., 28.),
                view::share(h.rate),
                22.,
                TEXT,
            );
            right(
                ui,
                b.right_top() + vec2(-14., 56.),
                format!("{} combos", h.combos),
                14.,
                MUTED,
            );
            readout(ui, *b, ("pinned", i), || {
                format!(
                    "{} with {}. {title} frequency {} across {} compatible combinations.",
                    ["A", "B"][i],
                    card_names(&h.cards),
                    view::share(h.rate),
                    h.combos
                )
            });
        }
        let delta = rect(p.x + 753., p.y + 122., 165., 82.);
        ui.painter().rect_filled(delta, 10, WELL);
        heading(ui, delta.min + vec2(14., 24.), "Change   B − A", 14., MUTED);
        heading(
            ui,
            delta.min + vec2(14., 54.),
            change(report.change),
            21.,
            tint(report.change),
        );
        readout(ui, delta, "blocker change", || {
            format!(
                "B minus A, {}",
                change(report.change)
                    .replace("Down <", "decrease of less than ")
                    .replace("Up <", "increase of less than ")
                    .replace(" pp", " percentage points")
            )
        });
        report.breakdown(ui, r, &mut self.row, &title);
        false
    }
}

fn group_title(c: Category) -> &'static str {
    match c {
        Category::HighCard => "High card",
        Category::OnePair => "One pair",
        Category::TwoPair => "Two pair",
        Category::ThreeOfAKind => "Three of a kind",
        Category::Straight => "Straight",
        Category::Flush => "Flush",
        Category::FullHouse => "Full house",
        Category::FourOfAKind => "Four of a kind",
        Category::StraightFlush => "Straight flush",
    }
}

impl ResultView {
    fn breakdown(&self, ui: &mut Ui, r: Rect, row: &mut usize, title: &str) {
        let p = r.min;
        let text = if self.hands[0].cards == self.hands[1].cards {
            "Same cards on both sides. Change a suit to see which hands drop out."
        } else {
            "Each row contributes to the action frequency above. Select a hand type to see how."
        };
        label(ui, p + vec2(0., 225.), text, 15., TEXT);
        let step = (246. / self.groups.len() as f32).min(40.);
        let centers = [264., 381., 504.];
        heading(ui, p + vec2(12., 259.), "Hand type", 14., MUTED);
        for (x, title) in centers.into_iter().zip(["With A", "With B", "B − A"]) {
            right(ui, p + vec2(x, 259.), title, 14., MUTED);
        }
        for (i, g) in self.groups.iter().enumerate() {
            let b = rect(p.x, p.y + 277. + step * i as f32, 518., step - 3.);
            let tag = ("effect", i);
            let resp = hit(ui, b, tag);
            let name = group_title(g.category);
            let [a, c] = g.sides.map(|s| view::share(s.contribution));
            resp.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    true,
                    i == *row,
                    format!(
                        "{name}, contributes {a} with A, {c} with B. Change {}",
                        change(g.delta_pp)
                    ),
                )
            });
            if resp.clicked() {
                *row = i;
                resp.request_focus();
                ui.ctx().request_discard("Selected hand type");
            }
            if resp.has_focus() {
                let next = if selection_key(ui, Key::ArrowDown) {
                    Some((i + 1) % self.groups.len())
                } else if selection_key(ui, Key::ArrowUp) {
                    Some((i + self.groups.len() - 1) % self.groups.len())
                } else {
                    None
                };
                if let Some(j) = next {
                    *row = j;
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(("effect", j))));
                    ui.ctx().request_discard("Selected hand type");
                }
            }
            ui.painter().rect_filled(
                b,
                6,
                if *row == i {
                    rgb(40, 61, 85)
                } else if resp.hovered() {
                    LINE
                } else {
                    WELL
                },
            );
            if resp.has_focus() {
                outline(ui, b, 6, TEXT);
            }
            heading(ui, b.left_center() + vec2(12., 0.), name, 15., TEXT);
            for (x, (s, col)) in centers.into_iter().zip([
                (a, TEXT),
                (c, TEXT),
                (change(g.delta_pp), tint(g.delta_pp)),
            ]) {
                right(ui, pos2(p.x + x, b.center().y), s, 14., col);
            }
        }
        let b = rect(p.x + 536., p.y + 247., 382., 274.);
        ui.painter().rect_filled(b, 12, WELL);
        let g = &self.groups[*row];
        let title_name = group_title(g.category);
        heading(ui, b.min + vec2(16., 25.), title_name, 18., TEXT);
        right(
            ui,
            b.right_top() + vec2(-16., 25.),
            change(g.delta_pp),
            17.,
            tint(g.delta_pp),
        );
        let mut summary = vec![format!("{title_name}. {title}.")];
        for (j, name) in [
            "Compatible combos",
            "Share of hands",
            "Action within group",
            "Contribution",
        ]
        .iter()
        .enumerate()
        {
            let y = b.top() + 86. + j as f32 * 28.;
            let col = if j == 3 { MINT } else { TEXT };
            label(ui, pos2(b.left() + 16., y), name, 14., col);
            for (k, h) in g.sides.iter().enumerate() {
                let x = b.left() + 268. + k as f32 * 98.;
                let side = ["A", "B"][k];
                if j == 0 {
                    right(ui, pos2(x, b.top() + 58.), side, 14., MUTED);
                }
                let s = match j {
                    0 => h.combos.to_string(),
                    1 => view::share(h.share),
                    2 => h.rate.map(view::share).unwrap_or_else(|| "—".into()),
                    _ => view::share(h.contribution),
                };
                right(ui, pos2(x, y), &s, 14., col);
                summary.push(format!("{name} {side} {s}."));
            }
        }
        ui.painter().hline(
            b.x_range().shrink(15.),
            b.top() + 190.,
            Stroke::new(1., LINE),
        );
        paragraph(
            ui,
            b.shrink(16.).with_min_y(b.top() + 202.),
            "Multiply the group’s share by how often it takes this action. Add the contributions to get the total.",
            MUTED,
        );
        readout(ui, b, "group explanation", || summary.join(" "));
        label(
            ui,
            p + vec2(128., 554.),
            "Only compatible hands change. Each keeps its strategy. Changes are in percentage points (pp).",
            14.,
            MUTED,
        );
    }
}
