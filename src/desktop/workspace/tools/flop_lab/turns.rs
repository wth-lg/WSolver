use super::*;
use crate::desktop::workspace::tools::deck;

pub(super) struct Selection {
    chosen: Vec<u8>,
}
impl Selection {
    pub(super) fn new(d: &FlopStudy) -> Self {
        let chosen = if d.turns.is_empty() {
            Self::all(d)
        } else {
            d.turns.clone()
        };
        Self { chosen }
    }
    fn all(d: &FlopStudy) -> Vec<u8> {
        (0..52).filter(|c| !d.source.board.contains(c)).collect()
    }
    pub(super) fn apply(self, mut d: FlopStudy) -> Result<felt::Snapshot, String> {
        if self.chosen.is_empty() {
            return Err("Choose at least one turn.".into());
        }
        d.turns = if self.chosen.len() == 49 {
            vec![]
        } else {
            self.chosen
        };
        felt::Snapshot::new(d)
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
        d: &FlopStudy,
    ) -> Option<bool> {
        heading(ui, head.left_center(), "Possible turns", 22., TEXT);
        if button(
            ui,
            rect(head.right() - 318., head.top(), 150., head.height()),
            "Cancel",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(false);
        }
        let n = self.chosen.len();
        if n > 0
            && button(
                ui,
                head.with_min_x(head.right() - 159.),
                "Use turns",
                Some(MINT),
            )
        {
            return Some(true);
        }
        panel(ui, area);
        let a = area.shrink(20.);
        let top = a.with_max_y(a.top() + 48.);
        let count = format!("{n} of 49 turns selected");
        heading(
            ui,
            top.left_center(),
            &count,
            19.,
            if n == 0 { GOLD } else { MINT },
        );
        if button(
            ui,
            rect(a.right() - 302., top.top(), 143., 42.),
            "All turns",
            None,
        ) || key(ui, Key::A)
        {
            self.chosen = Self::all(d);
            ui.ctx().request_discard("Allow every turn");
        }
        if button(
            ui,
            rect(a.right() - 150., top.top(), 150., 42.),
            "Clear turns",
            None,
        ) || key(ui, Key::C)
        {
            self.chosen.clear();
            ui.ctx().request_discard("Choose turns from scratch");
        }
        let blocked = n > 0 && self.chosen.iter().all(|c| d.source.example.contains(c));
        let help = if n == 0 {
            "Pick one or more cards below. Use All turns for a full study. Fewer turn cards usually need less memory."
        } else if blocked {
            "Your example hand blocks every selected turn. Choose a different hand or include another turn to see a price for it."
        } else if n == 49 {
            "Every turn can appear. Remove a card to rule it out, or clear the selection to build a smaller exercise."
        } else {
            "Only the highlighted turns can appear. Both players know this before betting on the flop, so their strategies can change."
        };
        paragraph(
            ui,
            rect(a.left(), top.bottom() + 11., a.width(), 55.),
            help,
            if blocked || n == 0 { GOLD } else { TEXT },
        );
        readout(
            ui,
            a.with_max_y(top.bottom() + 63.),
            "Selected turns",
            || format!("{count}. {help}"),
        );
        for (c, r, face) in deck::faces(a.with_min_y(top.bottom() + 68.)) {
            if d.source.board.contains(&c) {
                ui.painter().rect_filled(face, 7, WELL);
                ui.painter().text(
                    face.center(),
                    Align2::CENTER_CENTER,
                    "Flop",
                    bold(12.),
                    MUTED,
                );
                continue;
            }
            let on = self.chosen.contains(&c);
            let tile = hit(ui, r, ("Possible turn", c));
            let name = format!("Include {}", card_names(&[c]));
            tile.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, &name));
            ui.ctx()
                .accesskit_node_builder(tile.id, |node| node.set_selected(on));
            card(ui, face, c);
            if !on {
                ui.painter()
                    .rect_filled(face, 7, Color32::from_black_alpha(79));
            }
            if tile.hovered() || tile.has_focus() {
                outline(ui, face.expand(2.), 8, GOLD);
            } else if on && n < 49 {
                outline(ui, face.expand(2.), 8, MINT);
            }
            if on && n < 49 {
                let mark = face.right_top() + vec2(-9., 9.);
                let ink = Stroke::new(2., INK);
                ui.painter().circle_filled(mark, 8., MINT);
                ui.painter()
                    .line_segment([mark + vec2(-4., 0.), mark + vec2(-1., 3.)], ink);
                ui.painter()
                    .line_segment([mark + vec2(-1., 3.), mark + vec2(4., -3.)], ink);
            }
            if tile.clicked() {
                if on {
                    self.chosen.retain(|&x| x != c)
                } else {
                    self.chosen.push(c);
                    self.chosen.sort_unstable();
                }
                ui.ctx().request_discard("Update the turn set");
            }
        }
        None
    }
}
