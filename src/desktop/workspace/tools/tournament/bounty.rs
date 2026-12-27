//! Two active seats. Outcome tabs only read the last complete quote.
mod results;

use super::*;
use wsolver::icm::bounty::{self as engine, AllIn, BreakEven, Future, Kind, Seat};

struct Draft {
    stacks: String,
    prizes: String,
    heads: String,
    pair: [usize; 2],
    kind: Kind,
    future: Future,
}

pub(super) struct Panel {
    draft: Draft,
    quote: Result<AllIn, String>,
    outcome: Outcome,
    help: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Before,
    Win,
    Loss,
}

impl Default for Panel {
    fn default() -> Self {
        let draft = Draft {
            stacks: "120,80,100".into(),
            prizes: "120,60".into(),
            heads: "30,20,50".into(),
            pair: [0, 1],
            kind: Kind::Progressive,
            future: Future::Proportional,
        };
        Self {
            quote: draft.price(),
            draft,
            outcome: Outcome::Before,
            help: false,
        }
    }
}

impl Draft {
    fn price(&self) -> Result<AllIn, String> {
        let stacks = amounts(&self.stacks, "chip stacks")?;
        let prizes = amounts(&self.prizes, "regular prizes")?;
        let heads = amounts(&self.heads, "whole bounties")?;
        if heads.len() != stacks.len() {
            return Err(format!(
                "Enter one whole bounty per stack. You have {} stacks and {} bounties.",
                stacks.len(),
                heads.len()
            ));
        }
        if heads.iter().any(|&v| v < 0. || v.is_subnormal()) {
            return Err(
                "Enter zero or a positive bounty for each seat. Rescale very small amounts.".into(),
            );
        }
        // A nonzero decimal can parse as zero below the range of f64.
        for (input, values) in [(&self.heads, &heads), (&self.prizes, &prizes)] {
            for (token, &v) in input.split(',').zip(values) {
                let mantissa = token.split(['e', 'E']).next().unwrap();
                if v == 0. && mantissa.bytes().any(|b| matches!(b, b'1'..=b'9')) {
                    return Err(
                        "Amount too small. Change the prize and bounty units together.".into(),
                    );
                }
            }
        }
        engine::calculate(&stacks, &prizes, &heads, self.kind, self.future)?
            .all_in(self.pair[0], self.pair[1])
    }

    fn edit(&mut self, ui: &mut Ui, a: Rect) -> Result<bool, ()> {
        let x = a.left();
        let step = (a.height() / 445.).min(1.22);
        let at = |offset| a.top() + offset * step;
        let mut changed = false;
        let mut rejected = false;
        // Give long lists a third line at minimum width.
        for (i, (title, hint, input)) in [
            ("Chip stacks", "2–10 seats · Use commas", &mut self.stacks),
            ("Regular prizes", "Highest first", &mut self.prizes),
            ("Whole bounties", "In seat order", &mut self.heads),
        ]
        .into_iter()
        .enumerate()
        {
            let row = rect(x, at(i as f32 * 78.), a.width(), 72.);
            match edit(ui, row, title, hint, input) {
                Ok(edit) => changed |= edit,
                Err(()) => rejected = true,
            }
        }

        let n = self.stacks.split(',').count();
        if (2..=10).contains(&n) {
            let prior = self.pair;
            if self.pair.iter().any(|&i| i >= n) {
                self.pair = [0, 1];
            }
            for (side, title) in ["You", "Rival"].into_iter().enumerate() {
                let top = at(236. + side as f32 * 35.);
                label(ui, pos2(x, top + 15.), title, 14., TEXT);
                let width = ((a.width() - 42.) / n as f32).min(58.);
                for i in 0..n {
                    let r = rect(x + 42. + i as f32 * width, top, width - 2., 30.);
                    if option(ui, r, &(i + 1).to_string(), title, self.pair[side] == i) {
                        if self.pair[1 - side] == i {
                            self.pair.swap(0, 1);
                        } else {
                            self.pair[side] = i;
                        }
                    }
                }
            }
            if prior != self.pair {
                changed = true;

                ui.ctx().request_discard("Show the active seats");
            }
        } else {
            label(
                ui,
                pos2(x, at(232.)),
                "Enter 2–10 stacks to pick seats.",
                15.,
                MUTED,
            );
        }
        changed |= modes(
            ui,
            rect(x, at(312.), a.width(), 33.),
            &mut self.kind,
            [(Kind::Fixed, "Fixed KO"), (Kind::Progressive, "50/50 PKO")],
        );
        label(
            ui,
            pos2(x, at(360.)),
            match self.kind {
                Kind::Fixed => "The full bounty pays out in cash.",
                Kind::Progressive => "Half cash, half to the winner’s bounty.",
            },
            14.,
            MUTED,
        );
        changed |= modes(
            ui,
            rect(x, at(379.), a.width(), 33.),
            &mut self.future,
            [
                (Future::ImmediateOnly, "Cash only"),
                (Future::Proportional, "Proportional"),
            ],
        );
        label(
            ui,
            pos2(x, at(427.)),
            match self.future {
                Future::ImmediateOnly => "Regular prizes plus bounty cash now.",
                Future::Proportional => "Estimate future bounties by chip share.",
            },
            14.,
            MUTED,
        );

        if rejected { Err(()) } else { Ok(changed) }
    }
}

impl Panel {
    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) -> bool {
        let left = body.with_max_x(body.left() + (body.width() * 0.32).clamp(326., 390.));
        let main = body.with_min_x(left.right() + gap);
        panel(ui, left);
        let a = left.shrink(15.);
        let x = a.left();
        let y = a.top();
        heading(ui, pos2(x, y + 16.), "Bounties", 22., TEXT);
        let escape = !self.help
            && ui.memory(|m| m.top_modal_layer().is_none())
            && !ui.ctx().text_edit_focused()
            && ui.input(|i| i.key_pressed(Key::Escape));
        if button(
            ui,
            rect(a.right() - 108., y, 108., 32.),
            "Exact table",
            None,
        ) || escape
        {
            ui.ctx().request_discard("Back to exact ICM");
            return false;
        }
        let footer = a.bottom() - 36.;
        if button(
            ui,
            rect(x, footer, a.width() * 0.48, 36.),
            "Reset example",
            None,
        ) {
            *self = Self::default();
        }
        if button(
            ui,
            rect(a.center().x + 5., footer, a.width() * 0.5 - 5., 36.),
            "How it works",
            None,
        ) {
            self.help = true;
        }
        let pair = self.draft.pair;
        let controls = a.with_min_y(y + 45.).with_max_y(footer);
        match self.draft.edit(ui, controls) {
            Ok(true) => self.quote = self.draft.price(),
            Ok(false) => {}
            Err(()) => {
                self.quote = Err(format!(
                    "Input cleared. Use one line of up to {LIST_BYTES} bytes per list."
                ))
            }
        }
        if pair != self.draft.pair {
            self.outcome = Outcome::Before;
        }
        match &self.quote {
            Ok(q) => results::show(ui, main, gap, self.draft.pair, q, &mut self.outcome),
            Err(message) => {
                panel(ui, main);
                let area = main.shrink(24.);
                heading(
                    ui,
                    area.min + vec2(0., 16.),
                    "Check the tournament",
                    21.,
                    CORAL,
                );
                paragraph(ui, area.with_min_y(area.top() + 50.), message, TEXT);
                paragraph(
                    ui,
                    area.with_min_y(area.top() + 115.),
                    "Use positive stacks, prizes from highest to lowest and one bounty per seat. Use 0 for an unpaid place or a player with no bounty.",
                    MUTED,
                );
            }
        }
        if self.help {
            self.help = help(ui);
        }
        true
    }
}

fn modes<T: Copy + PartialEq>(ui: &Ui, r: Rect, value: &mut T, choices: [(T, &str); 2]) -> bool {
    let width = (r.width() - 6.) / 2.;
    for (i, (v, name)) in choices.into_iter().enumerate() {
        let area = rect(
            r.left() + i as f32 * (width + 6.),
            r.top(),
            width,
            r.height(),
        );
        if option(ui, area, name, "", *value == v) && *value != v {
            *value = v;
            ui.ctx().request_discard("Select pricing model");
            return true;
        }
    }
    false
}

fn option(ui: &Ui, r: Rect, name: &str, group: &str, selected: bool) -> bool {
    let b = hit(ui, r, ("bounty", group, name));
    b.widget_info(|| {
        WidgetInfo::selected(Role::RadioButton, true, selected, format!("{group} {name}"))
    });
    let p = ui.painter();
    let hot = b.hovered() || b.has_focus();
    p.rect_filled(
        r,
        7,
        if selected {
            MINT
        } else if hot {
            rgb(47, 61, 82)
        } else {
            rgb(34, 44, 60)
        },
    );
    if b.has_focus() {
        outline(ui, r, 7, TEXT);
    }
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        name,
        bold(14.),
        if selected { INK } else { TEXT },
    );
    b.clicked()
}

fn help(ui: &Ui) -> bool {
    let guide = [
        (
            "Set the field",
            "Enter stacks before posting. Use the same units for regular prizes and whole outstanding bounties. Leave out past winnings. Omitted prizes pay zero. Each comma-separated list fits one line of up to 100 bytes.",
        ),
        (
            "Who can collect?",
            "The larger stack can knock out the smaller one and survive a loss. Equal stacks can knock each other out. Fixed KO pays the full bounty. In PKO half moves to the winner’s bounty. The champion collects both bounties in full.",
        ),
        (
            "What counts toward total?",
            "Regular is the expected prize under equal-skill ICM. A player who goes out gets the last remaining prize. Add cash won this hand and estimated future receipts. The bounty on your head and its claimable part are shown separately.",
        ),
        (
            "Choose an estimate",
            "Cash only sets future receipts to zero. Proportional multiplies each player’s chip share by the remaining bounty pool after payment. It ignores skill, position and future matchups.",
        ),
        (
            "Win rate to break even",
            "This compares your all-in to keeping your starting value. No posts, dead chips or ties enter the price. A tie would leave stacks unchanged. Other seats sit out. Values use fractional units and round for display. No cards or strategy are assumed.",
        ),
    ];
    let modal = Modal::new(ui.make_persistent_id("bounty guide"))
        .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
        .backdrop_color(Color32::from_black_alpha(190))
        .show(ui.ctx(), |ui| {
            let (_, r) = ui.allocate_space(vec2(700., 466.));
            heading(ui, r.min + vec2(0., 17.), "How to read Bounties", 23., TEXT);
            if button(ui, rect(r.right() - 86., r.top(), 86., 34.), "Close", None) {
                ui.close();
            }
            for (i, (title, copy)) in guide.into_iter().enumerate() {
                let y = r.top() + 62. + i as f32 * 84.;
                heading(ui, pos2(r.left(), y), title, 16., MINT);
                paragraph(ui, r.with_min_y(y + 14.), copy, TEXT);
            }
        });
    !modal.should_close()
}
