use super::*;
mod custom;
use custom::Selection;
use presets::{TURN_BOARDS, turn_case, turn_number};

const NAMES: [&str; TURN_BOARDS.len()] = [
    "Queen high",
    "Three clubs",
    "Three fives",
    "Broadway cards",
    "Connected",
    "Ace high",
    "Jack high",
    "Two spades",
    "Paired tens",
    "Low and dry",
    "Third heart",
    "Four in a row",
    "Four sixes",
    "Ace on the turn",
    "Four diamonds",
    "Two pairs",
    "Paired ace",
];

#[derive(Default)]
pub(super) struct Gallery {
    index: usize,
    large: bool,
    called: bool,
    cards: Option<[Card; 6]>,
    editing: Option<Selection>,
}
pub(super) enum Pick {
    Choose,
    Exit,
    Study(Box<BoardStudy>),
}

impl Gallery {
    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect) -> Pick {
        if let Some(editing) = self.editing.as_mut() {
            if let Some(save) = editing.show(ui, head, area) {
                if save {
                    self.cards = Some(editing.cards);
                }
                self.editing = None;
                ui.ctx().request_discard("Return to the selected board");
            }
            return Pick::Choose;
        }
        let edit = head
            .with_min_x(head.right() - 330.)
            .with_max_x(head.right() - 170.);
        if button(ui, edit, "Edit cards", None) {
            let study = self.study();
            self.editing = Some(Selection::from_study(&study));
            ui.ctx().request_discard("Edit the turn cards");
            return Pick::Choose;
        }
        heading(ui, head.left_center(), "Turn boards", 20., TEXT);
        if button(ui, head.with_min_x(head.right() - 160.), "Examples", None)
            || key(ui, Key::Escape)
        {
            return Pick::Exit;
        }
        let split = area.left() + area.width() * 0.55;
        let left = area.with_max_x(split - 7.);
        let right = area.with_min_x(split + 7.);
        panel(ui, left);
        panel(ui, right);
        if let Some(cards) = self.cards {
            if custom::summary(ui, left.shrink(21.), &cards) {
                self.cards = None;
                ui.ctx().request_discard("Show the preset boards");
            }
        } else {
            crate::desktop::workspace::tools::boards::grid(
                ui,
                left.shrink(21.),
                &mut self.index,
                &NAMES,
                true,
                key,
            );
        }
        self.line(ui, right.shrink(22.))
    }
    fn study(&self) -> BoardStudy {
        if let Some([a, b, c, t, h, k]) = self.cards {
            return presets::turn_board([a, b, c, t], [h, k], self.large, self.called)
                .expect("six distinct cards");
        }
        turn_case(turn_number(self.index, self.large, self.called).unwrap())
            .expect("known turn setup")
    }
    fn line(&mut self, ui: &Ui, b: Rect) -> Pick {
        let step = (b.height() * 0.21).min(123.);
        let row = |y: f32, title: &str, left: &str, right: &str, on: &mut bool| {
            heading(ui, pos2(b.left(), y), title, 16., TEXT);
            let band = rect(b.left(), y + 22., b.width(), 43.);
            for (name, r, active) in [
                (left, band.with_max_x(b.center().x - 5.), false),
                (right, band.with_min_x(b.center().x + 5.), true),
            ] {
                if button(ui, r, name, (*on == active).then_some(MINT)) {
                    *on = active;
                    ui.ctx().request_discard("Choose earlier action");
                }
            }
        };
        row(
            b.top() + 10.,
            "Before the flop",
            "Single raise",
            "4-bet pot",
            &mut self.large,
        );
        row(
            b.top() + 10. + step,
            "Flop action",
            "Both check",
            "Bet and call",
            &mut self.called,
        );
        let number = turn_number(self.index, self.large, self.called).unwrap();
        let s = self.study();
        let go = b.with_min_y(b.bottom() - 44.);
        let detail = b
            .with_min_y(b.top() + 2. * step + 8.)
            .with_max_y(go.top() - 20.);
        ui.painter().rect_filled(detail, 11, rgb(16, 51, 52));
        let r = detail.shrink(16.);
        let pot = match (self.large, self.called) {
            (false, false) => 5.,
            (false, true) => 10.,
            (true, false) => 48.5,
            (true, true) => 97.5,
        };
        let paid = if self.large { 24.5 } else { 2.5 };
        let pots = format!("{pot} bb in play");
        let line = if self.called {
            format!("You checked and called a {paid} bb bet.")
        } else {
            "Both players checked the flop.".into()
        };
        let (id, name) = if self.cards.is_some() {
            ("Custom".into(), card_names(&s.board))
        } else {
            (format!("Case {number}"), NAMES[self.index].to_string())
        };
        let top = r.min + vec2(0., 10.);
        heading(ui, top, &pots, 19., MINT);
        right(ui, pos2(r.right(), top.y), &id, 14., TEXT);
        label(ui, top + vec2(0., 32.), &line, 15., TEXT);
        let size = (r.height() - 64.).min(97.);
        let width = size * 0.72;
        let y = r.top() + 61.;
        for (i, c) in s.example.iter().enumerate() {
            card(
                ui,
                rect(r.left() + i as f32 * (width + 7.), y, width, size),
                *c,
            );
        }
        let at = pos2(r.left() + 2. * width + 24., y + size / 2.);
        heading(ui, at - vec2(0., 12.), "Your example hand", 15., MINT);
        label(ui, at + vec2(0., 13.), "Big blind acts first", 14., TEXT);
        readout(ui, detail, "turn board line", || {
            format!(
                "{id}. {}. {pots}. {line} Your example hand {}. Big blind acts first.",
                name,
                card_names(&s.example)
            )
        });
        if button(ui, go, "Use this turn", Some(MINT)) || key(ui, Key::Enter) {
            return Pick::Study(Box::new(s));
        }
        Pick::Choose
    }
}
