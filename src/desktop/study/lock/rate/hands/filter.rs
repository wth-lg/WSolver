use super::*;
use crate::desktop::study::compare::HandQuery;
#[derive(Default)]
pub(super) struct Filter {
    text: String,
    pub rows: Vec<usize>,
    deals: f64,
    pub(super) joint: f64,
}

impl Filter {
    pub(super) fn apply(&mut self, data: &ActionChange) {
        self.rows.clear();
        self.deals = 0.;
        self.joint = 0.;
        let query = (!self.text.is_empty()).then(|| HandQuery::new(&self.text));
        for (i, h) in data.hands.iter().enumerate() {
            if query
                .as_ref()
                .is_none_or(|q| q.matches(&h.cards.map(card_name).concat()))
            {
                self.rows.push(i);
                self.deals += h.shares[1];
                self.joint += mass(h);
            }
        }
    }

    pub(super) fn active(&self) -> bool {
        !self.text.trim().is_empty()
    }

    pub(super) fn summary(&self, total: f64) -> String {
        let count = self.rows.len();
        let moves = if total > 0. {
            format!("That is {} of this action.", percent(self.joint / total))
        } else {
            "No hand takes this action.".into()
        };
        let label = if count == 1 {
            "One match".to_owned()
        } else {
            format!("{count} matches")
        };
        format!(
            "{label}   ·   {} of all deals   ·   {} percentage points toward the rate. {moves} Totals use unrounded values.",
            percent(self.deals),
            points(100. * self.joint)
        )
    }
}

impl Hands {
    // Recompute the index on edits and sort changes only. Keep full-game
    // denominators so a filtered hand contributes the same number of points.
    pub(super) fn find(&mut self, ui: &mut Ui, r: Rect, s: f32) -> bool {
        let id = ui.make_persistent_id("filter opening hands");
        if ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F))
        {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let choose = ui.memory(|m| m.has_focus(id)) && selection_key(ui, Key::Enter);
        let input = r.with_max_x(r.right() - 94.);
        let edit = ui.put(
            input,
            TextEdit::singleline(&mut self.filter.text)
                .id(id)
                .char_limit(24)
                .hint_text("A, AKs or AcKc  ·  Cmd F")
                .align(Align2::LEFT_CENTER)
                .margin(Margin::symmetric(8, 3))
                .font(FontId::proportional(15. * s)),
        );
        ui.ctx().accesskit_node_builder(id, |n| {
            n.set_label("Find opening hands by rank, class or cards")
        });
        if edit.has_focus() {
            outline(ui, input, 7, MINT);
        }
        let clear = control(ui, r.with_min_x(r.right() - 86.), "Clear", None, s);
        if clear {
            self.filter.text.clear();
            edit.request_focus();
        }
        if clear || edit.changed() {
            self.page = 0;
            self.last = None;
            self.filter.apply(&self.data);
        }
        choose
    }
}
