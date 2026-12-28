use super::{draft::Draft, spots::Spot};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::pot_limit::{
    Action::*,
    Street,
    preflop::{Game, Ledger},
};

// The original seats are already in postflop order, BB then button.
const TABLE: Game = Game {
    button: 1,
    stacks: [66, 60],
    small_blind: 1,
    big_blind: 2,
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Opening {
    Raise,
    Limp,
}

impl Opening {
    pub fn draft() -> Draft {
        Draft {
            opening: Some(Self::Raise),
            board: "Kc Td 7h".into(),
            hands: ["QhQdJh3s, AcAd8s6s:0.5", "KhKs9h8d:0.5, QcJs9s8c"].map(String::from),
            sizes: std::array::from_fn(|_| ["100", "0", "0"].map(String::from)),
            ..Draft::from(&Spot::new(Street::Flop))
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Raise => "Raise to 6 · Call",
            Self::Limp => "Limp · Check",
        }
    }

    pub fn line(self) -> [Ledger; 3] {
        let (first, reply) = match self {
            Self::Raise => (RaiseTo(6), Call(4)),
            Self::Limp => (Call(1), Check),
        };
        let posted = TABLE.replay(&[]).expect("fixed cash blinds");
        let btn = posted.play(1, first).expect("fixed button opening");
        let bb = btn.play(0, reply).expect("fixed big blind response");
        [posted, btn, bb]
    }

    pub fn edit(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let before = *self;
        let at = |dy| r.min + vec2(0., dy);
        heading(ui, at(16.), "From blinds", 21., TEXT);
        for (i, line) in [Self::Raise, Self::Limp].into_iter().enumerate() {
            let b = rect(r.right() - 260. + i as f32 * 134., r.top(), 126., 33.);
            let selected = *self == line;
            let response = button_response(ui, b, line.title(), selected.then_some(BLUE));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    response.enabled(),
                    selected,
                    line.title(),
                )
            });
            if response.clicked() {
                *self = line;
            }
        }
        let [posted, btn, bb] = self.line();
        let [a, b] = TABLE.stacks;
        let [big, small] = posted.committed();
        let start = format!(
            "Cash chips · No rake     BB {a} posts {big}    BTN {b} posts {small}    Pot {}",
            posted.pot()
        );
        label(ui, at(53.), &start, 14., MUTED);
        let [a, b] = bb.behind();
        let behind = format!(
            "Behind    BB {a}    ·    BTN {b}       Minimum bet {} chips",
            TABLE.big_blind
        );
        let names = match self {
            Self::Raise => ["BTN raises", "BB calls"],
            Self::Limp => ["BTN limps", "BB checks"],
        };
        let mut receipt = start;
        for (i, (from, to)) in [(posted, btn), (btn, bb)].into_iter().enumerate() {
            let y = 78. + i as f32 * 23.;
            let paid = to.committed()[1 - i];
            let cost = paid - from.committed()[1 - i];
            let cols = [
                names[i].to_string(),
                format!("Pay {cost}"),
                format!("Total paid {paid}"),
                format!("Pot {}", to.pot()),
            ];
            receipt.push_str(&format!(". {}", cols.join(", ")));
            for (j, text) in cols.into_iter().enumerate() {
                heading(
                    ui,
                    at(y) + vec2(r.width() * [0., 0.30, 0.5, 0.84][j], 0.),
                    text,
                    15.,
                    if j == 1 { GOLD } else { TEXT },
                );
            }
        }
        label(ui, at(127.), &behind, 15., MINT);
        readout(ui, r.with_max_y(at(140.).y), "opening", || {
            format!("{receipt}. {behind}")
        });
        before != *self
    }
}
