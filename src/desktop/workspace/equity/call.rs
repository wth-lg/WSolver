//! Equity owns the job and range edits. Only the price can change in-place.
mod detail;
mod list;
mod quiz;
mod result;

use super::*;
use omaha::call::{self as engine, Chart, Price};

// A caller who always loses gives up the whole bet, even when it is
// tiny compared to the pot. Scale tolerance to the amount at risk.
fn call_gain(price: Price, o: wsolver::equity::Outcome) -> f64 {
    let gain = price.value(o);
    if gain.abs() <= price.bet() * 1e-12 {
        0.
    } else {
        gain
    }
}

fn percent(fraction: f64) -> String {
    if fraction > 0. && fraction < 0.0001 {
        format!("{:.1e}%", 100. * fraction)
    } else if fraction > 0.9999 && fraction < 1. {
        ">99.99%".into()
    } else {
        format!("{:.2}%", 100. * fraction)
    }
}

pub(super) struct Report {
    chart: Chart,
    selected: usize,
    detail: Option<(usize, engine::Detail)>,
    list: list::List,
    quiz: Option<quiz::Quiz>,
}

pub(super) fn example() -> Setup {
    Setup {
        board: "2c 7d 9h Js Qs".into(),
        pot: "100".into(),
        oop: "Tc8cAcAd, Tc8cQhQd".into(),
        ip: "QhQd2h3d:0.5, Td8d3h4h:0.25, KsTs5d6d, 8c3s4s5s:0.75, TcAcQhQd:0.125, Tc8cAdKh, AdTc8cAc:0.5".into(),
        ..Setup::default()
    }
}

pub(super) fn calculate(
    board: &str,
    ranges: [&str; 2],
    stop: &AtomicBool,
    testing: bool,
) -> Result<Answer, String> {
    Ok(match engine::chart(board, ranges, 4, stop)? {
        Some(chart) => Answer::Call(Report {
            quiz: testing.then(|| quiz::Quiz::new(&chart)),
            chart,
            selected: 0,
            detail: None,
            list: list::List {
                reveal: true,
                ..Default::default()
            },
        }),
        None => Answer::Cancelled,
    })
}

impl Calculator {
    pub(in super::super) fn open_calls(&mut self, practice: bool) {
        if self.testing && practice {
            return;
        }
        self.mode = Mode::Pair(Game::Call);
        let valid = self.price().is_ok();
        self.invalidate(valid);
        self.testing = valid && practice;
    }

    pub(super) fn omaha_modes(&mut self, ui: &Ui, r: Rect) {
        let w = (r.width() - 6.) / 2.;
        for (i, (game, name)) in [(Game::Omaha, "Showdown"), (Game::Call, "Price a call")]
            .into_iter()
            .enumerate()
        {
            let active = self.mode == Mode::Pair(game);
            let slot = rect(r.left() + (w + 6.) * i as f32, r.top() + 116., w, 30.);
            if button(ui, slot, name, active.then_some(BLUE)) && !active {
                self.mode = Mode::Pair(game);
                self.invalidate(true);
                ui.ctx().request_discard("Switch Omaha calculation");
            }
        }
    }

    fn price(&self) -> Result<Price, String> {
        let pot = self.drafts[Game::Call as usize]
            .pot
            .trim()
            .parse()
            .map_err(|_| "Enter the pot before the bet.")?;
        let bet = self
            .wager
            .trim()
            .parse()
            .map_err(|_| "Enter the amount you need to call.")?;
        Price::new(pot, bet)
    }

    pub(super) fn call_form(&mut self, ui: &mut Ui, r: Rect) {
        let (x, y, w) = (r.left(), r.top() + 155., r.width());
        let setup = &mut self.drafts[Game::Call as usize];
        label(ui, pos2(x, y + 10.), "River board", 14., MUTED);
        if editor_link(ui, pos2(r.right(), y + 10.), "Pick cards", "equity call") {
            self.editor = Some((Editor::board(setup), setup.clone()));
        }
        let mut changed = field(
            ui,
            rect(x, y + 27., w, 34.),
            "River board",
            &mut setup.board,
            false,
        );
        let half = (w - 10.) / 2.;
        for (i, (title, text)) in [
            ("Pot before bet", &mut setup.pot),
            ("Bet to call", &mut self.wager),
        ]
        .into_iter()
        .enumerate()
        {
            let left = x + i as f32 * (half + 10.);
            label(ui, pos2(left, y + 80.), title, 14., MUTED);
            field(ui, rect(left, y + 94., half, 34.), title, text, false);
        }
        let start = y + 140.;
        let step = (r.bottom() - start - 102.) / 2.;
        for (i, (title, value)) in [
            ("Your hands", &mut setup.oop),
            ("Their hands after betting", &mut setup.ip),
        ]
        .into_iter()
        .enumerate()
        {
            let top = start + (step - 20.) * i as f32;
            let height = step - 32. + if i == 0 { -20. } else { 20. };
            label(ui, pos2(x, top + 8.), title, 14., MUTED);
            changed |= field(ui, rect(x, top + 23., w, height), title, value, true);
        }
        if changed {
            self.invalidate(false);
        }
        paragraph(
            ui,
            rect(x, r.bottom() - 100., w, 54.),
            "Use commas between hands. Try AcAd* to fill two cards or * for every hand at equal weight.",
            MUTED,
        );
        let action = rect(x, r.bottom() - 42., w, 42.);
        if self.busy() {
            if button(ui, action, "Cancel", None) {
                self.invalidate(false);
            }
        } else {
            let compare = button(
                ui,
                action.with_max_x(action.right() - 86.),
                "Compare call and fold",
                Some(MINT),
            );
            let test = button(
                ui,
                action.with_min_x(action.right() - 78.),
                "Try blind",
                None,
            );
            if (compare || test) && self.price().is_ok() {
                self.invalidate(true);
                self.testing = test;
                ui.ctx().request_discard("Start call chart or practice");
            }
        }
    }

    pub(super) fn call_result(&mut self, ui: &mut Ui, main: Rect, gap: f32) {
        let price = self.price();
        if let Ok(p) = price
            && let Some(Ok(Answer::Call(report))) = &mut self.result
        {
            report.show(ui, main, gap, p);
            return;
        }
        panel(ui, main);
        let error = price
            .err()
            .or_else(|| self.result.as_ref()?.as_ref().err().cloned());
        let (title, message, color) = if let Some(error) = error {
            (
                "Check the setup",
                error.chars().take(180).collect::<String>(),
                CORAL,
            )
        } else if self.busy() {
            (
                "Checking each hand…",
                "Removing shared cards and counting wins and ties on this Mac.".into(),
                MINT,
            )
        } else {
            (
                "Would you call?",
                "Include only hands your opponent bets. QhQd2h3d:0.5 means they bet that hand half the time. Choose Try blind to make a decision before seeing the answer.".into(),
                TEXT,
            )
        };
        let r = Rect::from_center_size(main.center(), vec2(440., 126.));
        heading(ui, r.min, title, 24., color);
        paragraph(ui, r.with_min_y(r.top() + 38.), &message, MUTED);
        readout(ui, r, "call status", || format!("{title}. {message}"));
    }
}

fn field(ui: &mut Ui, r: Rect, title: &str, text: &mut String, multi: bool) -> bool {
    let changed = input(ui, r, title, text, multi);
    // Text fields use rank + suit letters. The deck draws its own suit icons.
    if changed && !text.is_ascii() && text.len() <= wsolver::MAX_INPUT_BYTES {
        *text = text
            .replace('♣', "c")
            .replace('♦', "d")
            .replace('♥', "h")
            .replace('♠', "s")
            .replace(['\u{fe0e}', '\u{fe0f}'], "");
        ui.ctx().request_discard("Show pasted suit letters");
    }
    if text.len() <= INLINE_BYTES {
        ui.ctx()
            .accesskit_node_builder(ui.make_persistent_id(title), |n| n.set_label(title));
    }
    changed
}
