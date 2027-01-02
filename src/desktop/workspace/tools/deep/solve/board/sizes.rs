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

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Menu {
    bet: u16,
    raise: u16,
    multi: bool,
    warning: Option<&'static str>,
    depth: Option<usize>,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            bet: 4,
            raise: 2,
            multi: false,
            warning: None,
            depth: None,
        }
    }
}

impl Menu {
    pub(super) fn loaded(levels: &[Level]) -> Result<Self, String> {
        let error = "Use the bets and raise limits available in Board options.";
        let count = levels.len();
        if !(1..=4).contains(&count) {
            return Err(error.into());
        }
        let mask = |list: &[(&str, Size)], level: &Level| {
            list.iter().enumerate().fold(0u16, |m, (i, (_, s))| {
                if level.common.contains(s) {
                    m | (1 << i)
                } else {
                    m
                }
            })
        };
        let bet = mask(&BETS, &levels[0]);
        let raise = levels.get(1).map_or(2, |r| mask(&RAISES, r));
        let multi = bet.count_ones() > 1 || raise.count_ones() > 1;
        let menu = Self {
            bet,
            raise,
            multi,
            depth: Some(count - 1),
            warning: None,
        };
        if bet == 0
            || raise == 0
            || (bet & ((1 << (BETS.len() - 1)) - 1)).count_ones() > 4
            || (raise & ((1 << (RAISES.len() - 1)) - 1)).count_ones() > 4
            || menu
                .levels(2)
                .iter()
                .zip(levels)
                .any(|(a, b)| a.common != b.common || !b.overrides.is_empty())
        {
            return Err(error.into());
        }
        Ok(menu)
    }

    fn rounds(self, live: usize) -> usize {
        self.depth.unwrap_or(usize::from(live <= 4))
    }

    pub(super) fn levels(self, live: usize) -> Vec<Level> {
        let level = |items: &[(&str, Size)], mask: u16| Level {
            common: items
                .iter()
                .enumerate()
                .filter_map(|(i, &(_, s))| (mask & (1 << i) != 0).then_some(s))
                .collect(),
            overrides: vec![],
        };
        let mut menu = vec![level(&BETS, self.bet)];
        menu.extend(std::iter::repeat_n(
            level(&RAISES, self.raise),
            self.rounds(live),
        ));
        menu
    }

    pub(super) fn summary(self, live: usize) -> String {
        let list = |items: &[(&str, Size)], mask: u16| {
            items
                .iter()
                .enumerate()
                .filter_map(|(i, &(s, _))| (mask & (1 << i) != 0).then_some(s))
                .collect::<Vec<_>>()
                .join(" / ")
        };
        let bet = list(&BETS, self.bet);
        let raise = list(&RAISES, self.raise);
        let depth = self.rounds(live);
        if self.bet.count_ones() > 1 || self.raise.count_ones() > 1 {
            let opening = format!("Bets {bet}");
            return if depth == 0 {
                format!("{opening}, no raises")
            } else {
                format!("{opening}. Raise sizes {raise}. Limit {depth}")
            };
        }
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
        self.sizes.controls(ui, head, area, live, false);
    }
}

impl Menu {
    pub(super) fn controls(&mut self, ui: &Ui, head: Rect, area: Rect, live: usize, river: bool) {
        let s = self;
        let toggle = if s.multi {
            "Use one size"
        } else {
            "Combine sizes"
        };
        if button(
            ui,
            rect(head.right() - 512., head.top(), 168., head.height()),
            toggle,
            None,
        ) {
            s.multi = !s.multi;
            s.warning = None;
            if !s.multi {
                s.bet &= s.bet.wrapping_neg();
                s.raise &= s.raise.wrapping_neg();
            }
            ui.ctx().request_discard("Change how sizes are selected");
        }
        panel(ui, area);
        let b = area.shrink(22.);
        let mut select = |y, title: &str, labels: &[&str], current: u16, combine: bool| {
            heading(ui, b.min + vec2(0., y), title, 16., TEXT);
            let w = (b.width() + 8.) / labels.len() as f32;
            let mut chosen = current;
            for (i, &name) in labels.iter().enumerate() {
                let cell = rect(b.left() + w * i as f32, b.top() + y + 23., w - 8., 41.);
                if button(ui, cell, name, (current & (1 << i) != 0).then_some(BLUE)) {
                    let mask = if combine { current ^ (1 << i) } else { 1 << i };
                    let explicit = mask & ((1 << (labels.len() - 1)) - 1);
                    s.warning = if mask == 0 {
                        Some("Keep at least one size. Choose another before removing the last one.")
                    } else if explicit.count_ones() > 4 {
                        Some(
                            "Select up to four sizes plus the all-in. Clear a size before adding another.",
                        )
                    } else {
                        chosen = mask;
                        None
                    };
                    ui.ctx().request_discard("Edit sizing");
                }
            }
            chosen
        };
        s.bet = select(
            13.,
            "Opening bet as a share of the pot",
            &BETS.map(|v| v.0),
            s.bet,
            s.multi,
        );
        s.raise = select(
            113.,
            "Raise to a multiple of the current bet, or choose another size",
            &RAISES.map(|v| v.0),
            s.raise,
            s.multi,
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
            1 << s.depth.map_or(0, |k| k + 1),
            false,
        )
        .trailing_zeros() as usize;
        s.depth = depth.checked_sub(1);
        let summary = s.summary(live);
        let description = "Automatic allows one raise with up to four live players. Larger tables start with no raises. Bets round to half a big blind and stop at the player’s stack. Only legal actions appear.";
        let note=s.warning.unwrap_or(if river{"These choices apply only to the river. Use up to four sizes and an all-in. Check memory before training."}else if s.multi{"Choose up to four sizes and an all-in. Identical chip amounts merge. Check the tree in Mac limits."}else{"These sizes stay in use on later streets until you edit them. Check the tree in Mac limits."});
        let field = b.with_min_y(b.top() + 303.);
        ui.painter().rect_filled(field, 10, WELL);
        let p = field.shrink(17.);
        heading(ui, p.min + vec2(0., 8.), &summary, 17., MINT);
        paragraph(ui, p.with_min_y(p.top() + 30.), description, TEXT);
        paragraph(
            ui,
            p.with_min_y(p.top() + 79.),
            note,
            if s.warning.is_some() { CORAL } else { MUTED },
        );
        readout(ui, field, "sizes", || {
            format!("{summary}. {description} {note}")
        });
    }
}
