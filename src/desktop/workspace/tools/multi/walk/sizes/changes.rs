use super::*;
use wsolver::three::physical::sizing::Change;

pub(super) struct Table {
    rows: Vec<Change>,
    weighted: bool,
    start: usize,
}

impl Table {
    pub(super) fn new(rows: Vec<Change>) -> Self {
        let mut table = Self {
            rows,
            weighted: false,
            start: 0,
        };
        table.sort(false);
        table
    }

    fn sort(&mut self, weighted: bool) {
        self.weighted = weighted;
        self.start = 0;
        let cost = |h: &Change| if weighted { h.share * h.loss } else { h.loss };
        self.rows.sort_by(|a, b| {
            cost(b)
                .total_cmp(&cost(a))
                .then_with(|| a.cards.cmp(&b.cards))
        });
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        step: &Step,
        node: Node<'_>,
        row: &Row,
    ) -> bool {
        panel(ui, r);
        let r = r.shrink(18.);
        let (x, y, w) = (r.left(), r.top(), r.width());
        let pressed = |key| {
            ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
        };
        if button(
            ui,
            rect(r.right() - 137., y, 137., 38.),
            "Back to sizes",
            None,
        ) || pressed(Key::Escape)
        {
            return true;
        }
        let title = format!("Affected hands   ·   Seat {}", node.actor().unwrap() + 1);
        heading(ui, pos2(x, y + 18.), &title, 22., TEXT);
        for (i, &c) in step.board.iter().enumerate() {
            card(ui, rect(x + 287. + i as f32 * 35., y, 29., 40.), c);
        }
        for (weighted, name, dx, width) in [
            (false, "By hand loss", 445., 130.),
            (true, "By contribution", 305., 155.),
        ] {
            if button(
                ui,
                rect(r.right() - dx, y, width, 38.),
                name,
                (self.weighted == weighted).then_some(MINT),
            ) {
                self.sort(weighted);
                ui.ctx().request_discard("Reorder affected hands");
            }
        }
        let name = if row.sizes.is_empty() {
            "No bets or raises kept".to_owned()
        } else {
            format!("Kept {} bb", amounts(row))
        };
        let sub = format!(
            "{name}    ·    {} affected    ·    {} bb average loss",
            frequency(row.affected),
            value(row.loss)
        );
        deal::fit(ui, rect(x, y + 51., w, 25.), &sub, 16., MINT);
        let note = "A hand’s contribution is its loss times its share of all hands at this decision. Contributions add up to the average loss.";
        label(ui, pos2(x, y + 94.), note, 14., MUTED);
        readout(ui, rect(x, y + 46., w, 66.), "hands title", || {
            format!("{title}. Board {}. {sub}. {note}", card_names(&step.board))
        });
        let start = y + 146.;
        let end = r.bottom() - 52.;
        let n = (((end - start) / 43.) as usize).max(1);
        let len = self.rows.len();
        let last = len.saturating_sub(1) / n * n;
        self.start = (self.start / n * n).min(last);
        let prev = self.start > 0;
        let next = self.start + n < len;
        let bottom = r.bottom() - 38.;
        if prev
            && (button(ui, rect(x, bottom, 120., 38.), "Previous page", None)
                || pressed(Key::PageUp))
        {
            self.start -= n;
            ui.ctx().request_discard("Previous hands");
        } else if next
            && (button(
                ui,
                rect(r.right() - 120., bottom, 120., 38.),
                "Next page",
                Some(BLUE),
            ) || pressed(Key::PageDown))
        {
            self.start += n;
            ui.ctx().request_discard("More hands");
        } else if pressed(Key::Home) {
            self.start = 0;
            ui.ctx().request_discard("First hands");
        } else if pressed(Key::End) {
            self.start = last;
            ui.ctx().request_discard("Final hands");
        }
        let which = if self.weighted {
            "Highest contributions first"
        } else {
            "Largest hand losses first"
        };
        let pages = format!(
            "{}–{} of {}    ·    {which}",
            self.start + 1,
            (self.start + n).min(len),
            len
        );
        let foot = rect(x + 140., bottom, w - 280., 38.);
        ui.painter().text(
            foot.center(),
            Align2::CENTER_CENTER,
            &pages,
            bold(14.),
            MUTED,
        );
        readout(ui, foot, "pages", || pages.clone());

        let pos = |f: f32, mid| pos2(x + f * w, mid);
        let h = start - 19.;
        for (dx, title) in [
            (0.014, "Hand"),
            (0.255, "Original best"),
            (0.474, "Best remaining"),
        ] {
            heading(ui, pos(dx, h), title, 14., MUTED);
        }
        for (dx, title) in [
            (0.22, "Share"),
            (0.798, "Loss (bb)"),
            (0.985, "Contribution (bb)"),
        ] {
            right(ui, pos(dx, h), title, 14., MUTED);
        }
        let name =
            |a: Action| decision::name(a, node, node.choices().find(|&(m, _)| m == a).unwrap().1);
        let height = (end - start) / n as f32;
        for (i, h) in self.rows.iter().skip(self.start).take(n).enumerate() {
            let line = rect(x, start + i as f32 * height, w, height - 4.);
            let mid = line.center().y;
            ui.painter().rect_filled(line, 7, WELL);
            for (j, c) in h.cards.into_iter().enumerate() {
                card(ui, rect(x + 14. + j as f32 * 31., mid - 16., 24., 31.), c);
            }
            let (from, to) = (name(h.from), name(h.to));
            let (lost, weighted) = (value(h.loss), value(h.loss * h.share));
            let chance = frequency(h.share);
            right(ui, pos(0.22, mid), &chance, 15., TEXT);
            deal::fit(
                ui,
                Rect::from_min_size(pos(0.255, mid - 12.), vec2(w * 0.21, 24.)),
                &from,
                15.,
                TEXT,
            );
            deal::fit(
                ui,
                Rect::from_min_size(pos(0.474, mid - 12.), vec2(w * 0.195, 24.)),
                &to,
                15.,
                BLUE,
            );
            right(
                ui,
                pos(0.798, mid),
                &lost,
                15.,
                if self.weighted { TEXT } else { GOLD },
            );
            right(
                ui,
                pos(0.985, mid),
                &weighted,
                15.,
                if self.weighted { GOLD } else { TEXT },
            );
            readout(ui, line, ("lost", i), || {
                format!(
                    "{}. Share {chance}. {from} changes to {to}. Loss {lost} bb. Contribution {weighted} bb.",
                    card_names(&h.cards)
                )
            });
        }
        false
    }
}
