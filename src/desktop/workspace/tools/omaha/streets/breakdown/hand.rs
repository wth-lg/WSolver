use super::{super::practice::repeated, table::CLASSES, *};

impl Mix {
    /// Return an explorer index only when the user explicitly opens a hand.
    pub(super) fn hand(&mut self, ui: &Ui, r: Rect, name: &str, g: &Group) -> Option<usize> {
        let mut i = self.hand.unwrap_or_default().min(g.members.len() - 1);
        let n = g.members.len();
        let y = r.bottom() - 91.;
        let x = r.left();
        let w = (r.width() - 10.) * 0.5;
        if n > 1 {
            if button(ui, rect(x, y, w, 33.), "Previous hand", None) || shortcut(ui, Key::P) {
                i = (i + n - 1) % n;
            }
            if button(ui, rect(x + w + 10., y, w, 33.), "Next hand", None) || shortcut(ui, Key::N) {
                i = (i + 1) % n;
            }
            if shortcut(ui, Key::Home) {
                i = 0;
            }
            if shortcut(ui, Key::End) {
                i = n - 1;
            }
        }
        self.hand = Some(i);
        let item = &self.book.rows()[g.members[i]];
        let source = item.source;
        let best = item.made.best;
        let class = CLASSES
            .iter()
            .find(|(m, _)| *m == item.made_hand())
            .unwrap()
            .1;
        let freq = self.book.group(|h| h.source == source).actions[self.action].within;
        let focus = &self.moves[self.action];
        let p = |dy: f32| r.min + vec2(0., dy);
        heading(ui, p(12.), name, 19., TEXT);
        let count = format!("Hand {} of {n}", i + 1);
        right(ui, pos2(r.right(), p(12.).y), &count, 14., MUTED);
        cards(ui, p(41.), 44., &item.cards, &best.hole);
        if item.draws.straight | item.draws.flush != 0 {
            let explore = button_response(
                ui,
                rect(r.right() - 98., p(51.).y, 98., 38.),
                "Next cards",
                None,
            );
            explore
                .widget_info(|| WidgetInfo::labeled(Role::Button, explore.enabled(), "Next cards"));
            if explore.clicked() || shortcut(ui, Key::D) {
                self.next = Some(next::Next::open(&self.board, item.cards));
                ui.ctx()
                    .request_discard("See which cards complete the draw");
            }
            explore.on_hover_text("D · See straights, flushes and the strongest possible reply.");
        }
        label(ui, p(126.), "Share of range", 15., MUTED);
        right(ui, pos2(r.right(), p(126.).y), pct(item.share), 16., TEXT);
        label(ui, p(155.), &focus.name, 15., MINT);
        right(ui, pos2(r.right(), p(155.).y), rate(freq), 16., MINT);
        let title = format!("Best five  ·  {class}");
        heading(ui, p(199.), &title, 16., TEXT);
        let w_card = 36.;
        cards(ui, p(223.), w_card, &best.hole, &best.hole);
        cards(ui, p(223.) + vec2(98., 0.), w_card, &best.board, &[]);
        label(
            ui,
            p(293.),
            "2 private cards   +   3 from the board",
            14.,
            MUTED,
        );
        readout(ui, r.with_max_y(y - 1.), "one reached hand", || {
            format!(
                "{name}. {count}. {}. Share of the full range {}. {} {}. {title}. Use {} with {} on the board.",
                card_names(&item.cards),
                pct(item.share),
                focus.name,
                rate(freq),
                card_names(&best.hole),
                card_names(&best.board)
            )
        });
        if button(ui, rect(x, r.bottom() - 42., w, 42.), "Group stats", None)
            || shortcut(ui, Key::H)
        {
            self.hand = None;
            ui.ctx().request_discard("Read group totals");
        }
        let open = button(
            ui,
            rect(x + w + 10., r.bottom() - 42., w, 42.),
            "Open hand",
            Some(MINT),
        ) && !repeated(ui);
        open.then_some(source)
    }
}
