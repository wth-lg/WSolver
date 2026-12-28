use super::{
    library::{ROWS, pager},
    *,
};
impl Panel {
    pub(super) fn edit(&mut self, ui: &mut Ui, r: Rect, first: bool) -> Option<Intent> {
        let n = self.draft.len();
        let p = r.min;
        text(
            ui,
            p + vec2(0., 18.),
            format!("Personal drill   ·   {n} / {} questions", sets::QUESTIONS),
            24.,
            TEXT,
        );
        if button(ui, rect(r.right() - 230., p.y, 108., 36.), "My sets", None) {
            return Some(Intent::Open(Page::List));
        }
        if n == 0 {
            text(
                ui,
                p + vec2(0., 108.),
                "No hands in this draft yet",
                22.,
                TEXT,
            );
            text(
                ui,
                p + vec2(0., 159.),
                "Choose a live hand in a solved river Study, then select Keep hand.",
                16.,
                MUTED,
            );
            if control(
                ui,
                rect(p.x, p.y + 214., 168., 38.),
                "Go back",
                false,
                first,
            )
            .clicked()
            {
                return Some(Intent::Close);
            }
            return None;
        }
        let field = rect(p.x, p.y + 60., r.width() - 226., 40.);
        ui.painter().rect_filled(field, 8, WELL);
        let edit = ui.put(
            field.shrink2(vec2(12., 6.)),
            TextEdit::singleline(&mut self.name)
                .hint_text("Name your drill (up to 32 characters)")
                .font(FontId::proportional(17.))
                .char_limit(sets::NAME_LIMIT)
                .frame(Frame::NONE)
                .desired_width(f32::INFINITY),
        );
        edit.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Drill name"));
        if first {
            edit.request_focus();
        }
        outline(ui, field, 8, if edit.has_focus() { MINT } else { LINE });
        if self.book.is_some()
            && button(
                ui,
                rect(field.right() + 14., field.top(), 212., field.height()),
                "Save on this Mac",
                Some(MINT),
            )
        {
            return Some(Intent::Save);
        }
        text(
            ui,
            p + vec2(0., 126.),
            "Save the cards, betting lines and strategy on this Mac. Your answers and progress will also be saved.",
            15.,
            MUTED,
        );

        pager(ui, r, &mut self.offset, n);
        for (i, item) in self.draft.iter().enumerate().skip(self.offset).take(ROWS) {
            let row = rect(
                p.x,
                p.y + 154. + (i - self.offset) as f32 * 58.,
                r.width(),
                52.,
            );
            ui.painter().rect_filled(row, 8, WELL);
            let q = item.question();

            let y = row.center().y;
            text(ui, pos2(p.x + 14., y), i + 1, 15., MUTED);
            for (left, cards) in [(54., q.hand.as_slice()), (148., q.board.as_slice())] {
                for (j, &c) in cards.iter().enumerate() {
                    card(ui, rect(p.x + left + j as f32 * 33., y - 20., 28., 39.), c);
                }
            }
            let info = format!(
                "{}   ·   {} bb pot   ·   {} bb to call",
                play::seat(q.actor),
                chips(q.pot),
                chips(q.price)
            );
            label(ui, pos2(p.x + 345., y), &info, 15., TEXT);
            readout(ui, row.with_max_x(r.right() - 120.), ("draft", i), || {
                format!(
                    "Hand {}. Board {}. {info}",
                    card_names(&q.hand),
                    card_names(&q.board)
                )
            });
            let b = keyed_button(
                ui,
                rect(r.right() - 112., y - 17., 100., 34.),
                "Remove",
                None,
                ("remove", i),
            );
            b.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Remove question {}", i + 1))
            });
            if b.clicked() {
                return Some(Intent::Remove(i));
            }
        }
        if button(
            ui,
            rect(r.right() - 324., r.bottom() - 37., 144., 36.),
            "Discard draft",
            None,
        ) {
            return Some(Intent::Open(Page::Discard));
        }
        if button(
            ui,
            rect(r.right() - 166., r.bottom() - 37., 166., 36.),
            if self.from_study {
                "Back to Study"
            } else {
                "Back to workspace"
            },
            None,
        ) {
            return Some(Intent::Close);
        }
        None
    }
}
