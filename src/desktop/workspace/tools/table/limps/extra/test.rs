//! One player tries a different strategy. All five opponents stay put.
use super::{Comparison, FULL, Screen, methods, signed};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::sampled::six::{Challenge, Gains};

#[derive(Default)]
pub(super) struct Test {
    pub open: bool,
    seat: usize,
    screen: Screen<Challenge>,
}

impl Drop for Test {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Test {
    pub fn start(&mut self, c: &Arc<Comparison>) {
        self.open = true;
        if matches!(self.screen, Screen::Ready(_)) {
            return;
        }
        self.seat = c.original.actor;
        let game = c.clone();
        self.screen = Screen::launch(move |stop| game.test(stop)?.ok_or("Stopped.".into()));
    }

    pub fn show(&mut self, ui: &Ui, row: Rect, left: Rect, side: Rect, c: &Arc<Comparison>) {
        if self.screen.running(
            ui,
            row,
            left.union(side),
            "Testing both strategies…",
            "Fitting one alternative per player, then scoring it on fresh cards",
        ) {
            return;
        }
        heading(ui, row.left_center(), "Strategy test", 20., TEXT);
        if button(
            ui,
            row.with_min_x(row.right() - 153.),
            "Back to hands",
            None,
        ) || (ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            self.open = false;
            ui.ctx().request_discard("Return to prices");
            return;
        }
        panel(ui, left);
        panel(ui, side);
        let s = match &self.screen {
            Screen::Ready(s) => s,
            Screen::Error(e) => {
                paragraph(ui, left.shrink(22.), e, GOLD);
                readout(ui, left, "test stopped", || e.clone());
                if button(
                    ui,
                    side.shrink(22.).with_max_y(side.top() + 68.),
                    "Try again",
                    Some(MINT),
                ) {
                    self.start(c);
                    ui.ctx().request_discard("Retry test");
                }
                return;
            }
            _ => return,
        };
        let run = format!(
            "{}   ·   {} fit deals   ·   {} scored   ·   {:.0} effective",
            methods::name(c.continuation.original().rule()),
            s.fit.accepted,
            s.test.accepted,
            s.effective_samples
        );
        let header = row
            .with_min_x(row.left() + 162.)
            .with_max_x(row.right() - 165.);
        label(ui, header.left_center(), &run, 15., MUTED);
        readout(ui, header, "test setup", || run.clone());
        let mut decisions = [0; 6];
        for d in c.continuation.decisions() {
            decisions[d.actor] += 1;
        }
        self.seat = results(ui, left.shrink(18.), s, self.seat, decisions);
        detail(
            ui,
            side.shrink(18.),
            self.seat,
            &s.seats[self.seat],
            decisions[self.seat],
        );
    }
}

fn results(ui: &Ui, b: Rect, s: &Challenge, mut selected: usize, decisions: [usize; 6]) -> usize {
    let at = |y| b.min + vec2(0., y);
    heading(ui, at(12.), "Gain from switching", 20., TEXT);
    right(
        ui,
        b.right_top() + vec2(0., 12.),
        "All hands   ·   bb",
        15.,
        MINT,
    );
    let cols = [0.55, 0.76, 0.97].map(|x| x * b.width());
    label(ui, at(55.) + vec2(12., 0.), "Player", 15., MUTED);
    for (x, name) in cols.into_iter().zip(["Original", "New", "Change"]) {
        right(ui, at(55.) + vec2(x, 0.), name, 15., MUTED);
    }
    readout(ui, b.with_max_y(b.top() + 70.), "gains", || {
        "Gain from switching in big blinds across all hands. Choose a player.".into()
    });
    let max = s
        .seats
        .iter()
        .flat_map(|g| [g.original.ticks, g.retrained.ticks])
        .map(f64::abs)
        .fold(0.001, f64::max);
    let step = ((b.height() - 144.) / 6.).min(72.);
    for (i, g) in s.seats.iter().enumerate() {
        let tile = Rect::from_min_size(at(77. + i as f32 * step), vec2(b.width(), step - 5.));
        let enabled = decisions[i] > 0;
        let ink = if enabled { TEXT } else { MUTED };
        ui.painter()
            .rect_filled(tile, 9, if selected == i { rgb(31, 53, 62) } else { WELL });
        let y = tile.left_center() - vec2(0., 3.);
        heading(ui, y + vec2(12., 0.), FULL[i], 16., ink);
        if !enabled {
            right(
                ui,
                tile.right_center() - vec2(14., 3.),
                "No moves left",
                15.,
                MUTED,
            );
            readout(ui, tile, ("inactive", i), || {
                format!("{}. No moves left.", FULL[i])
            });
            continue;
        }
        let hit = hit(ui, tile, ("player switch", i));
        outline(
            ui,
            tile,
            9,
            if hit.has_focus() {
                TEXT
            } else if hit.hovered() || selected == i {
                MINT
            } else {
                LINE
            },
        );
        let text = amounts(g);
        let alert = g
            .difference
            .standard_error
            .is_some_and(|se| g.difference.ticks > 2. * se);
        let change = if alert { GOLD } else { TEXT };
        for (j, v) in text.iter().enumerate() {
            let end = y + vec2(cols[j], 0.);
            right(ui, end, v, 16., [TEXT, MINT, change][j]);
            if j < 2 && g.fitted[j] > 0 {
                let value = [g.original.ticks, g.retrained.ticks][j];
                let width = b.width() * 0.16;
                let bar = rect(end.x - width, tile.bottom() - 10., width, 3.);
                ui.painter().rect_filled(bar, 2, LINE);
                ui.painter().rect_filled(
                    bar.with_max_x(bar.left() + width * (value.abs() / max) as f32),
                    2,
                    if value < 0. { MUTED } else { [BLUE, MINT][j] },
                );
            }
        }
        hit.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!(
                    "{}. Original {}. New {}. Change {} bb.",
                    FULL[i], text[0], text[1], text[2]
                ),
            )
        });
        if hit.clicked() {
            selected = i;
            ui.ctx().request_discard("Read this player");
        }
    }
    let note = "Gain compares a different plan with staying put. Gold flags a larger gain beyond two standard errors.";
    let tip = b.with_min_y(at(80. + step * 6.).y);
    paragraph(ui, tip, note, MUTED);
    readout(ui, tip, "test rule", || note.into());
    selected
}

fn amounts(g: &Gains) -> [String; 3] {
    let mut values = [g.original, g.retrained, g.difference].map(|x| {
        if x.ticks.abs() >= 1e-5 && x.ticks.abs() < 0.001 {
            format!("{:+.5}", x.ticks * 0.5)
        } else if x.ticks.abs() > 0. && x.ticks.abs() < 1e-5 {
            "≈0".into()
        } else {
            signed(x.ticks)
        }
    });
    for (i, n) in g.fitted.into_iter().enumerate() {
        if n == 0 {
            values[i] = "—".into();
            values[2] = "—".into();
        }
    }
    values
}

fn detail(ui: &Ui, b: Rect, seat: usize, g: &Gains, decisions: usize) {
    let at = |y| b.min + vec2(0., y);
    heading(ui, at(12.), FULL[seat], 20., TEXT);
    let positions = if decisions == 1 {
        "1 decision".into()
    } else {
        format!("{decisions} decisions")
    };
    right(ui, b.right_top() + vec2(0., 12.), &positions, 15., MUTED);
    let names = ["Original", "New", "Change"];
    let values = amounts(g);
    let mut text = format!("{}. {positions}.", FULL[seat]);
    for (j, x) in [g.original, g.retrained, g.difference]
        .into_iter()
        .enumerate()
    {
        let card = Rect::from_min_size(at(50. + 75. * j as f32), vec2(b.width(), 68.));
        ui.painter().rect_filled(card, 9, WELL);
        let p = card.min + vec2(12., 20.);
        let name = names[j];
        let ink = [TEXT, MINT, BLUE][j];
        let amount = &values[j];
        heading(ui, p, name, 16., ink);
        right(
            ui,
            card.right_top() + vec2(-12., 20.),
            format!("{amount} bb"),
            17.,
            ink,
        );
        let support = if j < 2 {
            format!("{} of {} rows fitted", g.fitted[j], decisions * 169)
        } else {
            "New minus original".into()
        };
        let se = match x.standard_error {
            Some(v) if amount != "—" && v > 0. && v < 0.001 => "SE <0.001 bb".into(),
            Some(v) if amount != "—" => format!("SE {:.3} bb", v * 0.5),
            _ => "SE unavailable".into(),
        };
        label(ui, p + vec2(0., 27.), &support, 14., MUTED);
        right(ui, card.right_top() + vec2(-12., 47.), &se, 14., MUTED);
        text += &format!(" {name} {amount} bb. {support}. {se}.");
    }
    let gap = g.difference;
    let message = if g.fitted.contains(&0) {
        "Too little coverage to compare."
    } else if gap.standard_error.is_none_or(|v| gap.ticks.abs() <= 2. * v) {
        "The change is hard to separate from noise."
    } else if gap.ticks < 0. {
        "The switch earned less after training."
    } else {
        "The switch earned more after training."
    };
    heading(ui, at(302.), message, 16., GOLD);
    let what = "Only this player switched. Each row is one hand at one decision. Rows with no fit deals kept their old strategy.";
    let limit = "SE measures sampling error on fresh cards. It excludes training and fitting noise. This test cannot prove equilibrium.";
    paragraph(ui, b.with_min_y(at(326.).y), what, TEXT);
    paragraph(ui, b.with_min_y(at(387.).y), limit, MUTED);
    readout(ui, b, "test detail", || {
        format!("{text} {message} {what} {limit}")
    });
}
