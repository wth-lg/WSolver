use super::*;
use crate::desktop::workspace::tools::boards;
use wsolver::table::external::board::presets::TURN_BOARDS;

const NAMES: [&str; TURN_BOARDS.len()] = [
    "Queen high",
    "Three clubs",
    "Three fives",
    "Three diamonds",
    "Connected",
    "Ace high",
    "Jack high",
    "Two spades",
    "Paired tens",
    "Low and dry",
    "Two hearts",
    "Ten, nine, eight",
    "Three sixes",
    "King high, two spades",
    "Low diamonds",
    "Paired tens, nine",
    "Ace, eight, three",
];

pub(super) struct Gallery {
    index: usize,
    large: bool,
}
impl Gallery {
    pub(super) fn new(large: bool) -> Self {
        Self { index: 0, large }
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
    ) -> Option<Option<felt::Snapshot>> {
        heading(ui, head.left_center(), "Flop boards", 22., TEXT);
        if button(ui, head.with_min_x(head.right() - 155.), "Examples", None)
            || key(ui, Key::Escape)
        {
            return Some(None);
        }
        let split = area.left() + area.width() * 0.55;
        let left = area.with_max_x(split - 7.);
        let right = area.with_min_x(split + 7.);
        panel(ui, left);
        panel(ui, right);
        boards::grid(ui, left.shrink(21.), &mut self.index, &NAMES, false, key);
        let a = right.shrink(22.);
        let line = |y, h| rect(a.left(), a.top() + y, a.width(), h);
        let title = NAMES[self.index];
        heading(ui, line(0., 26.).left_center(), title, 20., TEXT);
        let band = line(43., 43.);
        if button(
            ui,
            band.with_max_x(a.center().x - 5.),
            "Single raise",
            (!self.large).then_some(MINT),
        ) || key(ui, Key::Num1)
        {
            self.large = false;
            ui.ctx().request_discard("Start after a single raise");
        }
        if button(
            ui,
            band.with_min_x(a.center().x + 5.),
            "4-bet pot",
            self.large.then_some(MINT),
        ) || key(ui, Key::Num2)
        {
            self.large = true;
            ui.ctx().request_discard("Start after four folds");
        }
        let id = 1 + 2 * self.index + usize::from(self.large);
        let d = FlopStudy::numbered(id).expect("numbered flop");
        let hand = d.source.example;
        let b = &d.source.board;
        let layout = line(109., 112.);
        ui.painter().rect_filled(layout, 12, rgb(16, 51, 52));
        let w = ((layout.width() - 72.) / 5.).min(54.);
        let pos = |i: usize| {
            layout.center().x - (5. * w + 58.) / 2.
                + (w + 7.) * i as f32
                + if i > 2 { 30. } else { 0. }
        };
        for (i, label) in [(0, "FLOP"), (3, "YOUR HAND")] {
            heading(ui, pos2(pos(i), layout.top() + 17.), label, 12., MINT);
        }
        for (i, &c) in b.iter().chain(hand.iter()).enumerate() {
            card(ui, rect(pos(i), layout.top() + 32., w, 70.), c);
        }
        let info = if self.large {
            "48.5 bb   ·   Four players folded"
        } else {
            "5 bb   ·   Two players dealt in"
        };
        let scope = if self.large {
            format!(
                "Only {} may come on the turn. Both players know that before the flop bet.",
                setup::turns(&d)
            )
        } else {
            "Every possible turn and river is included. Each player can bet half the pot on all three streets.".to_string()
        };
        heading(ui, line(238., 25.).left_center(), info, 16., TEXT);
        if self.large {
            setup::turn_faces(ui, line(278., 58.), &d.turns);
            paragraph(
                ui,
                line(281., 76.).with_min_x(a.left() + 111.),
                "Only these two turns are possible. Both players know this on the flop.",
                MUTED,
            );
        } else {
            paragraph(ui, line(278., 96.), &scope, MUTED);
        }
        let note = format!("Case {id}    ·    64 rounds");
        label(ui, line(364., 24.).left_center(), &note, 15., MUTED);
        let included = if self.large {
            format!("Possible turns {}.", card_names(&d.turns))
        } else {
            String::new()
        };
        readout(ui, a, "flop case", || {
            format!(
                "Case {id}. {title}. Board {}. Your hand {}. {info}. {scope} {included} 64 rounds.",
                card_names(b),
                card_names(&hand)
            )
        });
        if button(
            ui,
            a.with_min_y(a.bottom() - 44.),
            "Use this flop",
            Some(MINT),
        ) || key(ui, Key::Enter)
        {
            return Some(Some(felt::Snapshot::new(d).expect("valid case")));
        }
        None
    }
}
