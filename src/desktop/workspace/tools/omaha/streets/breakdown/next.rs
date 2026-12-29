use super::{super::super::report::category, *};
use wsolver::equity::omaha::profile::{Board, Completion};

pub(super) struct Next {
    hand: [Card; 4],
    options: Vec<Completion>,
    selected: usize,
}

impl Next {
    pub(super) fn open(board: &[Card], hand: [Card; 4]) -> Self {
        let options = Board::new(board)
            .expect("validated range board")
            .draws()
            .completions(hand)
            .expect("reached hand");
        Self {
            hand,
            options,
            selected: 0,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, side: Rect, turn: bool) -> bool {
        if button(
            ui,
            side.with_min_y(side.bottom() - 42.),
            "Back to hand",
            None,
        ) || shortcut(ui, Key::Escape)
            || shortcut(ui, Key::D)
        {
            return false;
        }
        let straight = self.options.iter().filter(|c| c.straight.is_some()).count();
        let flush = self.options.iter().filter(|c| c.flush.is_some()).count();
        let n = self.options.len();
        let best = self.options.iter().filter(|c| c.made.nuts).count();
        let safe = self.options.iter().filter(|c| c.made.unbeaten()).count();
        let total = format!(
            "{n} different {} {}",
            if turn { "turn" } else { "river" },
            if n == 1 { "card" } else { "cards" }
        );
        let overlap = format!(
            "{straight} straight   ·   {flush} flush   ·   {} both",
            straight + flush - n
        );
        cards(ui, r.min + vec2(0., 4.), 43., &self.hand, &[]);
        heading(ui, r.min + vec2(223., 17.), &total, 21., TEXT);
        label(ui, r.min + vec2(223., 49.), &overlap, 16., MUTED);
        let info = "Choose a card. S makes a straight, F a flush. Count each card once.";
        label(ui, r.min + vec2(0., 92.), info, 15., TEXT);
        readout(ui, r.with_max_y(r.top() + 106.), "draw hand", || {
            format!("{}. {total}. {overlap}. {info}", card_names(&self.hand))
        });

        let grid = r.with_min_y(r.top() + 116.).with_max_y(r.bottom() - 65.);
        let bottom = self.grid(ui, grid);
        if grid.bottom() - bottom > 103. {
            removal(
                ui,
                rect(grid.left(), bottom + 11., grid.width(), 88.),
                &self.options[self.selected],
            );
        }
        let line = format!(
            "Unbeaten now   {safe} of {n}      ·      Best rank on the board   {best} of {n}"
        );
        let limit = if turn {
            "All live cards count here. The opponent’s range and the river can change the result."
        } else {
            "These are possible cards. The opponent’s range can change how often they appear."
        };
        heading(ui, r.left_bottom() - vec2(0., 41.), &line, 15., MINT);
        label(ui, r.left_bottom() - vec2(0., 12.), limit, 14., MUTED);
        readout(ui, r.with_min_y(r.bottom() - 58.), "draw summary", || {
            format!("{line}. {limit}")
        });
        explain(
            ui,
            side.with_max_y(side.bottom() - 55.),
            &self.options[self.selected],
        );
        true
    }

    fn grid(&mut self, ui: &Ui, r: Rect) -> f32 {
        let n = self.options.len();
        let columns = 10;
        let w = (r.width() / columns as f32).min(83.);
        let h = (r.height() / n.div_ceil(columns) as f32).min(104.);
        let card_w = (w - 17.).min((h - 31.) / 1.36).min(45.);
        let old = self.selected;
        if shortcut(ui, Key::ArrowRight) {
            self.selected = (old + 1) % n;
        }
        if shortcut(ui, Key::ArrowLeft) {
            self.selected = (old + n - 1) % n;
        }
        if shortcut(ui, Key::Home) {
            self.selected = 0;
        }
        if shortcut(ui, Key::End) {
            self.selected = n - 1;
        }
        for (i, c) in self.options.iter().enumerate() {
            let slot = rect(
                r.left() + w * (i % columns) as f32,
                r.top() + h * (i / columns) as f32,
                w,
                h,
            )
            .shrink(2.);
            let b = hit(ui, slot, ("possible", c.card));
            let selected = i == self.selected;
            let (tag, kind) = match (c.straight.is_some(), c.flush.is_some()) {
                (true, true) => ("Both", "straight and flush"),
                (true, _) => ("S", "straight"),
                _ => ("F", "flush"),
            };
            b.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    b.enabled(),
                    selected,
                    format!("Try {}", card_names(&[c.card])),
                )
            });
            ui.ctx()
                .accesskit_node_builder(b.id, |node| node.set_description(kind));
            ui.painter().rect_filled(
                slot,
                8,
                if selected {
                    MINT
                } else if b.hovered() {
                    LINE
                } else {
                    WELL
                },
            );
            if b.has_focus() {
                outline(ui, slot.expand(1.), 9, GOLD);
            }
            card(
                ui,
                Rect::from_center_size(
                    slot.center_top() + vec2(0., 5. + card_w * 0.68),
                    vec2(card_w, card_w * 1.36),
                ),
                c.card,
            );
            ui.painter().text(
                slot.center_bottom() - vec2(0., 11.),
                Align2::CENTER_CENTER,
                tag,
                bold(13.),
                if selected { INK } else { TEXT },
            );
            if b.on_hover_text(format!("{}  ·  {kind}", card_names(&[c.card])))
                .clicked()
            {
                self.selected = i;
            }
        }
        if old != self.selected {
            ui.ctx().request_discard("Show selected draw card");
        }
        r.top() + n.div_ceil(columns) as f32 * h
    }
}

fn removal(ui: &Ui, r: Rect, c: &Completion) {
    let m = c.made;
    let title = format!(
        "Ways to make the best hand   ·   {} of {} blocked",
        m.blocked, m.top_pairs
    );
    let note = if m.nuts {
        "You make the highest possible hand on this board. Count two-card combinations that could tie it, then remove every one that uses any of your four cards."
    } else if m.unbeaten() {
        "You hold a card in every stronger combination. Those combinations are possible on the board alone, but no opponent can hold them against your hand."
    } else if m.blocked == m.top_pairs {
        "You block every way to make the very best hand. A weaker combination can still beat you. Compare the two hands on the right."
    } else {
        "Count ways to make the highest possible hand with two private cards. At least one combination remains after removing your four cards."
    };
    ui.painter().rect_filled(r, 10, WELL);
    heading(ui, r.min + vec2(13., 21.), &title, 15., BLUE);
    paragraph(ui, r.shrink(13.).with_min_y(r.top() + 38.), note, MUTED);
    readout(ui, r, "card removal", || format!("{title}. {note}"));
}

fn explain(ui: &Ui, r: Rect, c: &Completion) {
    let m = c.made;
    let status = if m.best.rank < c.reply.rank {
        "Can be beaten"
    } else if m.best.rank == c.reply.rank {
        "Can tie for best"
    } else {
        "Ahead of every hand"
    };
    let why = if m.nuts {
        "Best rank on this board"
    } else if m.unbeaten() {
        "Your cards block better hands"
    } else {
        "See the strongest legal reply"
    };
    let col = if m.unbeaten() { MINT } else { GOLD };
    card(ui, rect(r.left(), r.top(), 40., 54.), c.card);
    heading(ui, r.min + vec2(54., 13.), status, 18., col);
    label(ui, r.min + vec2(54., 42.), why, 14., MUTED);
    let mut rows = vec![("Your best", m.best)];
    for v in [c.straight, c.flush].into_iter().flatten() {
        if rows.iter().all(|(_, s)| s.rank != v.rank) {
            rows.push(("Also makes", v));
        }
    }
    rows.push(("Best reply", c.reply));
    let step = ((r.height() - 114.) / rows.len() as f32).min(108.);
    let size = ((step - 34.) / 1.36).min(44.);
    let mut text = format!("{}. {status}. {why}.", card_names(&[c.card]));
    for (i, (title, five)) in rows.iter().enumerate() {
        let at = r.min + vec2(0., 66. + i as f32 * step);
        let title = format!("{title}  ·  {}", category(five.category));
        heading(ui, at + vec2(0., 8.), &title, 15., TEXT);
        let origin = at + vec2(0., 25.);
        cards(ui, origin, size, &five.hole, &five.hole);
        cards(
            ui,
            origin + vec2(size * 2. + 26., 0.),
            size,
            &five.board,
            &[],
        );
        text.push_str(&format!(
            " {title}. {} with {}.",
            card_names(&five.hole),
            card_names(&five.board)
        ));
    }
    let info = "Two private cards + three from the board. The reply excludes your four cards.";
    paragraph(ui, r.with_min_y(r.bottom() - 45.), info, MUTED);
    readout(ui, r, "next card explanation", || format!("{text} {info}"));
}
