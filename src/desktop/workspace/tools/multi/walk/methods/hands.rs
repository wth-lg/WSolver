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

pub(super) struct Page {
    rows: Vec<Row>,
    impact: bool,
    first: usize,
    selected: Option<usize>,
}

impl Page {
    pub(super) fn new(c: &Comparison) -> Self {
        let hands = c.trials().each_ref().map(|t| &t.analysis.decision.hands);
        let rows = hands[0]
            .iter()
            .enumerate()
            .filter_map(|(i, h)| {
                Some(Row {
                    index: i,
                    cards: h.cards,
                    weight: [h.share?, hands[1][i].share?],
                    change: c.hand_change(i)?,
                })
            })
            .collect();
        let mut page = Self {
            rows,
            impact: false,
            first: 0,
            selected: None,
        };
        page.sort(false);
        page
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

    pub(super) fn show(&mut self, ui: &Ui, area: Rect, c: &Comparison, node: Node<'_>) -> bool {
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
        if button(
            ui,
            rect(r.right() - 137., y, 137., 38.),
            "Back to actions",
            None,
        ) || escape(ui)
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
            "Play change shows how much this hand shifts between moves. Arrows give the change in bb for copying the other mix here. Impact weights {a} → {b} by the hand’s share in {a}. Select a hand to see each move."
        );
        let ok = c.trials().iter().all(|v| v.stop == Stop::Target);
        let status = if ok {
            "Both met the goal"
        } else {
            "Check accuracy before using these changes"
        };
        let hint = rect(x, y + 56., w, 43.);
        paragraph(ui, hint, &note, MUTED);
        readout(ui, hint, "shared hands", || {
            format!("{title}. Board {}. {note}", card_names(c.board()))
        });
        let start = y + 132.;
        let space = r.bottom() - start - 54.;
        let n = ((space / 46.) as usize).max(1);
        let count = self.rows.len();
        let last = count.saturating_sub(1) / n * n;
        self.first = (self.first / n * n).min(last);
        let pressed = |k| {
            ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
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
