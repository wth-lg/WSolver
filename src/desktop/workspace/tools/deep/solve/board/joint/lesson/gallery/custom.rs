use super::*;

const SLOTS: [&str; 6] = [
    "First flop card",
    "Second flop card",
    "Third flop card",
    "Turn card",
    "First hand card",
    "Second hand card",
];

pub(super) struct Selection {
    pub cards: [Card; 6],
    slot: usize,
}

impl Selection {
    pub(super) fn from_study(s: &BoardStudy) -> Self {
        let [a, b, c, t] = s.board[..] else {
            unreachable!("turn board")
        };
        let [h, k] = s.example;
        Self {
            cards: [a, b, c, t, h, k],
            slot: 0,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect) -> Option<bool> {
        heading(ui, head.left_center(), "Edit turn cards", 20., TEXT);
        let cancel = head
            .with_min_x(head.right() - 330.)
            .with_max_x(head.right() - 170.);
        if button(ui, cancel, "Cancel", None) || key(ui, Key::Escape) {
            return Some(false);
        }
        if button(
            ui,
            head.with_min_x(head.right() - 160.),
            "Use cards",
            Some(MINT),
        ) {
            return Some(true);
        }
        panel(ui, area);
        let b = area.shrink(18.);
        let h = (b.height() * 0.18).clamp(74., 124.);
        let w = h * 0.73;
        let y = b.top() + 35.;
        let x = b.left() + 15.;
        let offset = |i: usize| x + i as f32 * (w + 11.) + (i / 3 + (i / 4)) as f32 * 35.;
        let top = b.with_max_y(y + h + 15.);
        ui.painter().rect_filled(top, 11, rgb(16, 51, 52));
        for (i, name) in [(0, "FLOP"), (3, "TURN"), (4, "YOUR HAND")] {
            heading(ui, pos2(offset(i), y - 18.), name, 13., MINT);
        }
        if key(ui, Key::ArrowLeft) {
            self.slot = (self.slot + 5) % 6;
        }
        if key(ui, Key::ArrowRight) {
            self.slot = (self.slot + 1) % 6;
        }
        for (i, &c) in self.cards.iter().enumerate() {
            let r = rect(offset(i), y, w, h);
            let item = hit(ui, r, ("turn slot", i));
            if item.clicked() {
                self.slot = i;
                ui.ctx().request_discard("Change the selected card");
            }
            let selected = self.slot == i;
            if selected || item.hovered() || item.has_focus() {
                outline(ui, r.expand(4.), 10, if selected { MINT } else { TEXT });
            }
            card(ui, r, c);
            item.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("{}. {}. Selected {selected}", SLOTS[i], card_names(&[c])),
                )
            });
        }
        let prompt = pos2(offset(5) + w + 39., y + h * 0.5);
        heading(ui, prompt - vec2(0., 16.), SLOTS[self.slot], 19., MINT);
        label(
            ui,
            prompt + vec2(0., 15.),
            "Pick a replacement below.",
            15.,
            TEXT,
        );
        let text = "Select a card above or move left and right with the arrow keys. Cards already in use are set aside.";
        label(ui, pos2(b.left(), top.bottom() + 26.), text, 14., MUTED);
        readout(ui, top, "turn card editor", || {
            format!("{}. Pick a replacement below. {text}", SLOTS[self.slot])
        });
        let grid = b.with_min_y(top.bottom() + 52.);
        let [_, _, _, _, h, k] = self.cards;
        if let Some(c) = picker::select(ui, grid, &self.cards[..4], &[h, k]) {
            self.cards[self.slot] = c;
            self.slot = (self.slot + 1) % 6;
            ui.ctx().request_discard("Replace a turn or hand card");
        }
        None
    }
}

pub(super) fn summary(ui: &Ui, b: Rect, cards: &[Card; 6]) -> bool {
    heading(ui, b.min + vec2(0., 10.), "Your board", 18., TEXT);
    let h = ((b.width() - 72.) / 2.9).min(154.);
    let w = h * 0.72;
    let y = b.center().y - h * 0.5 - 8.;
    let x = b.center().x - 2. * w - 27.;
    heading(ui, pos2(x, y - 27.), "FLOP", 14., MUTED);
    heading(ui, pos2(x + 3. * w + 54., y - 27.), "TURN", 14., MINT);
    for (i, &c) in cards[..4].iter().enumerate() {
        card(
            ui,
            rect(
                x + i as f32 * (w + 9.) + if i == 3 { 27. } else { 0. },
                y,
                w,
                h,
            ),
            c,
        );
    }
    readout(ui, b, "custom turn board", || {
        format!(
            "Flop {}. Turn {}.",
            card_names(&cards[..3]),
            card_names(&cards[3..4])
        )
    });
    button(ui, b.with_min_y(b.bottom() - 44.), "Preset boards", None)
}
