use super::*;
use wsolver::table::streets::Size::{self, AllIn, Pot, Times};

const BETS: [(&str, Size); 9] = [
    ("25%", Pot(2500)),
    ("33%", Pot(3300)),
    ("50%", Pot(5000)),
    ("67%", Pot(6700)),
    ("75%", Pot(7500)),
    ("100%", Pot(10000)),
    ("125%", Pot(12500)),
    ("150%", Pot(15000)),
    ("Shove", AllIn),
];
const RAISES: [(&str, Size); 6] = [
    ("2×", Times(200)),
    ("2.5×", Times(250)),
    ("3×", Times(300)),
    ("4×", Times(400)),
    ("Pot raise", Pot(10000)),
    ("All-in", AllIn),
];

#[derive(Clone, Copy)]
pub(super) struct Menu {
    bet: usize,
    raise: usize,
    depth: Option<usize>,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            bet: 2,
            raise: 1,
            depth: None,
        }
    }
}

impl Menu {
    fn rounds(self, live: usize) -> usize {
        self.depth.unwrap_or(usize::from(live <= 4))
    }

    pub(super) fn levels(self, live: usize) -> Vec<Level> {
        let level = |s| Level {
            common: vec![s],
            overrides: vec![],
        };
        let mut menu = vec![level(BETS[self.bet].1)];
        menu.extend(std::iter::repeat_n(
            level(RAISES[self.raise].1),
            self.rounds(live),
        ));
        menu
    }

    pub(super) fn summary(self, live: usize) -> String {
        let bet = BETS[self.bet].0;
        let raise = RAISES[self.raise].0;
        let depth = self.rounds(live);
        if depth == 0 {
            format!("{bet} bet, no raises")
        } else if depth == 1 {
            format!("{bet} bet, one raise ({raise})")
        } else {
            format!("{bet} bet, up to {depth} raises ({raise})")
        }
    }
}

impl Budget {
    pub(super) fn edit_sizes(&mut self, ui: &Ui, head: Rect, area: Rect, live: usize) {
        heading(ui, head.left_center(), "Board bet sizes", 19., TEXT);
        if button(
            ui,
            rect(head.right() - 334., head.top(), 148., head.height()),
            "Reset sizes",
            None,
        ) {
            self.sizes = Menu::default();
            ui.ctx().request_discard("Reset board sizes");
        }
        if button(
            ui,
            head.with_min_x(head.right() - 175.),
            "Review options",
            Some(MINT),
        ) || key(ui, Key::Escape)
        {
            self.sizing = false;
            ui.ctx().request_discard("Review board sizes");
            return;
        }
        panel(ui, area);
        let b = area.shrink(22.);
        let select = |y, title: &str, labels: &[&str], current: usize| {
            heading(ui, b.min + vec2(0., y), title, 16., TEXT);
            let w = (b.width() + 8.) / labels.len() as f32;
            let mut chosen = current;
            for (i, &name) in labels.iter().enumerate() {
                let cell = rect(b.left() + w * i as f32, b.top() + y + 23., w - 8., 41.);
                if button(ui, cell, name, (current == i).then_some(BLUE)) {
                    chosen = i;
                    ui.ctx().request_discard("Edit sizing");
                }
            }
            chosen
        };
        let s = &mut self.sizes;
        s.bet = select(
            13.,
            "Opening bet as a share of the pot",
            &BETS.map(|v| v.0),
            s.bet,
        );
        s.raise = select(
            113.,
            "Raise to a multiple of the current bet, or choose another size",
            &RAISES.map(|v| v.0),
            s.raise,
        );
        let depth = select(
            213.,
            "Maximum raises after the bet",
            &[
                "Automatic",
                "No raises",
                "One raise",
                "Two raises",
                "Three raises",
            ],
            s.depth.map_or(0, |k| k + 1),
        );
        s.depth = depth.checked_sub(1);
        let summary = s.summary(live);
        let description = "Automatic allows one raise with up to four live players. Larger tables start with no raises. Bets round to half a big blind and stop at the player’s stack. Only legal actions appear.";
        let note = "These sizes stay in use on later streets until you edit them. Open Mac limits to check the tree.";
        let field = b.with_min_y(b.top() + 303.);
        ui.painter().rect_filled(field, 10, WELL);
        let p = field.shrink(17.);
        heading(ui, p.min + vec2(0., 8.), &summary, 17., MINT);
        paragraph(ui, p.with_min_y(p.top() + 30.), description, TEXT);
        paragraph(ui, p.with_min_y(p.top() + 79.), note, MUTED);
        readout(ui, field, "sizes", || {
            format!("{summary}. {description} {note}")
        });
    }
}
