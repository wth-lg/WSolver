//! The exact card pairs that reach this decision in both solutions.
mod detail;
use super::*;
use moves::signed;
use wsolver::three::physical::methods::HandChange;

struct Row {
    index: usize,
    cards: [Card; 2],
    weight: [f64; 2],
    change: HandChange,
}

impl Row {
    fn impact(&self) -> f64 {
        self.weight[0] * self.change.delta[0]
    }
}

#[derive(Default)]
pub(super) struct Page {
    query: String,
    rows: Vec<Row>,
    impact: bool,
    first: usize,
    selected: Option<usize>,
}

impl Page {
    pub(super) fn new(c: &Comparison) -> Self {
        let mut page = Self::default();
        page.filter(c);
        page
    }

    fn filter(&mut self, c: &Comparison) {
        let search = (!self.query.is_empty()).then(|| fields::HandQuery::new(&self.query));
        let hands = c.trials().each_ref().map(|t| &t.analysis.decision.hands);
        self.rows = hands[0]
            .iter()
            .enumerate()
            .filter_map(|(i, h)| {
                if let Some(q) = &search
                    && !q.matches(&h.cards.map(card_name).concat())
                {
                    return None;
                }
                Some(Row {
                    index: i,
                    cards: h.cards,
                    weight: [h.share?, hands[1][i].share?],
                    change: c.hand_change(i)?,
                })
            })
            .collect();
        self.sort(self.impact);
    }

    fn find(&mut self, ui: &mut Ui, r: Rect, c: &Comparison, reset: bool) {
        let id = ui.make_persistent_id("find shared hands");
        let active = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        if active && ui.input_mut(|v| v.consume_key(Modifiers::COMMAND, Key::F)) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let open = active
            && ui.memory(|m| m.has_focus(id))
            && ui.input_mut(|v| v.consume_key(Modifiers::NONE, Key::Enter));
        let input = r.with_max_x(r.right() - 82.);
        let edit = ui.put(
            input,
            TextEdit::singleline(&mut self.query)
                .id(id)
                .char_limit(24)
                .hint_text("Find QQ, AKs or QsQh   ·   Cmd F")
                .align(Align2::LEFT_CENTER)
                .margin(Margin::symmetric(8, 3))
                .font(FontId::proportional(15.)),
        );
        ui.ctx().accesskit_node_builder(id, |n| {
            n.set_label("Find a shared hand by rank, class or cards")
        });
        if edit.has_focus() {
            outline(ui, input, 7, MINT);
        }
        let clear = button(ui, r.with_min_x(r.right() - 74.), "Clear", None) || reset;
        if clear {
            self.query.clear();
            edit.request_focus();
            ui.ctx().request_discard("Show all shared hands");
        }
        if clear || edit.changed() {
            self.filter(c);
        }
        if open && !self.rows.is_empty() {
            self.selected = Some(0);
            focus(ui, "Back to hands");
        }
    }

    fn sort(&mut self, impact: bool) {
        self.first = 0;
        self.impact = impact;
        let score = |h: &Row| {
            if impact {
                h.impact().abs()
            } else {
                h.change.distance
            }
        };
        self.rows
            .sort_unstable_by(|x, y| score(y).total_cmp(&score(x)).then(x.cards.cmp(&y.cards)));
    }

    pub(super) fn show(&mut self, ui: &mut Ui, area: Rect, c: &Comparison, node: Node<'_>) -> bool {
        panel(ui, area);
        let r = area.shrink(19.);
        if let Some(i) = self.selected {
            match detail::show(ui, r, c, node, self, i) {
                detail::Go::List => {
                    self.selected = None;
                    self.first = i;
                    let id = ui.make_persistent_id(("compare hand", self.rows[i].index));
                    ui.memory_mut(|m| m.request_focus(id));
                    ui.ctx().request_discard("Return to shared hands");
                }
                detail::Go::Hand(j) => {
                    self.selected = Some(j);
                    focus(ui, "Back to hands");
                }
                detail::Go::Stay => {}
            }
            return false;
        }
        let (x, y, w) = (r.left(), r.top(), r.width());
        let [a, b] = c.trials().each_ref().map(|t| t.name);
        let reset = escape(ui);
        if button(
            ui,
            rect(r.right() - 137., y, 137., 38.),
            "Back to actions",
            None,
        ) || (reset && self.query.is_empty())
        {
            return true;
        }
        for (active, title, dx) in [(false, "By play change", 439.), (true, "By impact", 290.)] {
            if button(
                ui,
                rect(r.right() - dx, y, 140., 38.),
                title,
                (self.impact == active).then_some(MINT),
            ) {
                self.sort(active);
                ui.ctx().request_discard("Reorder matching hands");
            }
        }
        let seat = c.trials()[0].analysis.decision.seat + 1;
        let title = format!("Seat {seat}   ·   Shared hands");
        heading(ui, pos2(x, y + 18.), &title, 22., TEXT);
        for (i, &card_id) in c.board().iter().enumerate() {
            card(ui, rect(x + 274. + i as f32 * 34., y, 28., 39.), card_id)
        }
        let note = format!(
            "Select a hand to see each move. Arrows show the gain or loss in bb. Impact weights {a} → {b} by the hand’s share in {a}."
        );
        let ok = c.trials().iter().all(|v| v.stop == Stop::Target);
        let status = if ok {
            "Both met the goal"
        } else {
            "Check accuracy before using these changes"
        };
        let hint = rect(x, y + 56., w - 351., 43.);
        paragraph(ui, hint, &note, MUTED);
        readout(ui, hint, "shared hands", || {
            format!("{title}. Board {}. {note}", card_names(c.board()))
        });
        self.find(ui, rect(r.right() - 338., y + 54., 338., 40.), c, reset);
        if self.rows.is_empty() {
            let title = "No shared hands match";
            let tip = "Try a rank (Q), one card (Qs), a class (QQ, AKs or AKo) or two cards (QsQh). Both strategies must reach this decision with the hand, and the board can block cards.";
            let t = r.with_min_y(y + 135.).shrink(16.);
            ui.painter().rect_filled(t, 10, WELL);
            heading(ui, t.min + vec2(20., 34.), title, 20., TEXT);
            paragraph(ui, t.shrink(20.).with_min_y(t.top() + 65.), tip, MUTED);
            readout(ui, t, "no shared matches", || format!("{title}. {tip}"));
            return false;
        }
        let start = y + 132.;
        let space = r.bottom() - start - 54.;
        let n = ((space / 46.) as usize).max(1);
        let count = self.rows.len();
        let last = count.saturating_sub(1) / n * n;
        self.first = (self.first / n * n).min(last);
        let pressed = |k| {
            ui.memory(|m| {
                m.allows_interaction(ui.layer_id())
                    && !m.has_focus(ui.make_persistent_id("find shared hands"))
            }) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
        };
        let bottom = r.bottom() - 38.;
        let prev = self.first > 0 && button(ui, rect(x, bottom, 124., 38.), "Previous page", None);
        let next = self.first < last
            && button(
                ui,
                rect(r.right() - 124., bottom, 124., 38.),
                "Next page",
                Some(BLUE),
            );
        let old = self.first;
        if prev || pressed(Key::PageUp) {
            self.first = self.first.saturating_sub(n);
        } else if next || pressed(Key::PageDown) {
            self.first = (self.first + n).min(last);
        } else if pressed(Key::Home) {
            self.first = 0
        } else if pressed(Key::End) {
            self.first = last
        }
        if old != self.first {
            ui.ctx().request_discard("Page through matching hands");
        }
        let end = (self.first + n).min(count);
        let shown = if end == self.first + 1 {
            end.to_string()
        } else {
            format!("{}–{end}", self.first + 1)
        };
        let pages = format!("{shown} of {count}   ·   {status}");
        let foot = rect(x + 137., bottom, w - 274., 38.);
        ui.painter().text(
            foot.center(),
            Align2::CENTER_CENTER,
            &pages,
            bold(14.),
            if ok { MUTED } else { GOLD },
        );
        readout(ui, foot, "shared hands pages", || pages.clone());

        let h = space / n as f32;
        let stops = [0.224, 0.371, 0.505, 0.681, 0.859, 0.985];
        heading(ui, pos2(x + 13., start - 18.), "Hand", 14., MUTED);
        let names = [
            "Play change".to_owned(),
            format!("{a} share"),
            format!("{b} share"),
            format!("{a} → {b}"),
            format!("{b} → {a}"),
            "Impact".into(),
        ];
        for (i, name) in names.iter().enumerate() {
            right(ui, pos2(x + w * stops[i], start - 18.), name, 14., MUTED);
        }
        for (k, row) in self.rows.iter().skip(self.first).take(n).enumerate() {
            let band = rect(x, start + k as f32 * h, w, h - 4.);
            let pick = hit(ui, band, ("compare hand", row.index));
            ui.painter().rect_filled(
                band,
                8,
                if pick.hovered() {
                    rgb(35, 46, 61)
                } else {
                    WELL
                },
            );
            if pick.has_focus() {
                outline(ui, band, 8, TEXT);
            }
            let mid = band.center().y;
            for (j, &v) in row.cards.iter().enumerate() {
                card(ui, rect(x + 13. + j as f32 * 31., mid - 16., 24., 32.), v);
            }
            let [sa, sb] = row.weight.map(frequency);
            let [da, db] = row.change.delta.map(signed);
            let (moved, impact) = (frequency(row.change.distance), signed(row.impact()));
            for (i, v) in [&moved, &sa, &sb, &da, &db, &impact]
                .into_iter()
                .enumerate()
            {
                let active = if self.impact { 5 } else { 0 };
                let color = if i == active { MINT } else { TEXT };
                right(ui, pos2(x + stops[i] * w, mid), v, 15., color);
            }
            pick.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("Inspect {}", row.cards.map(card_name).concat()),
                )
            });
            ui.ctx().accesskit_node_builder(pick.id, |n| n.set_description(
                format!(
                    "{}. Play change {moved}. {a} share {sa}. {b} share {sb}. From {a} to {b} {da} bb. From {b} to {a} {db} bb. Impact {impact} bb.",
                    card_names(&row.cards)
                )
            ));
            if pick
                .on_hover_text("See every move with this hand")
                .clicked()
            {
                self.selected = Some(self.first + k);
                focus(ui, "Back to hands");
            }
        }
        false
    }
}
