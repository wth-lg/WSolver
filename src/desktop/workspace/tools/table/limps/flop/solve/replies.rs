//! What could a single seat gain by changing its play?
use super::super::super::SHORT;
use super::{FULL, Flop, Screen, Study, bb, grouped, name};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::sampled::six::flop::Test;

#[derive(Default)]
pub(super) struct Panel {
    pending: Screen<Test>,
    open: bool,
    seat: usize,
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.pending.stop();
    }
}

impl Panel {
    pub(super) fn open(&mut self, study: &Arc<Study>) {
        self.open = true;
        if !matches!(self.pending, Screen::Ready(_)) {
            self.seat = study.plan().start().first();
            let model = study.clone();
            self.pending = Screen::launch(move |stop| {
                model.test_replies(stop)?.ok_or("Testing stopped.".into())
            });
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        row: Rect,
        area: Rect,
        board: &[u8],
        study: &Study,
    ) -> bool {
        if !self.open {
            return false;
        }
        if self.pending.running(
            ui,
            row,
            area,
            "Testing replies…",
            "Finding changes on one sample and measuring them on another",
        ) {
            return true;
        }
        let f = study.plan().start();
        let title = format!(
            "Test replies   ·   {}   ·   {} bb pot",
            name(study.rule()),
            bb(f.pot() as u32)
        );
        heading(ui, row.left_center(), &title, 18., TEXT);
        readout(
            ui,
            row.with_max_x(row.left() + 382.),
            "reply heading",
            || title.clone(),
        );
        if button(ui, row.with_min_x(row.right() - 132.), "Back to hand", None) {
            self.open = false;
            ui.ctx().request_discard("Return to the same hand");
            return true;
        }
        match &self.pending {
            Screen::Ready(test) => {
                let left = area.with_max_x(area.left() + area.width() * 0.604);
                let side = area.with_min_x(left.right() + 12.);
                table(ui, left, f, test, &mut self.seat);
                detail(ui, side, f, test, board, self.seat);
            }
            Screen::Error(message) => {
                panel(ui, area);
                paragraph(ui, area.shrink(22.), message, CORAL);
                readout(ui, area, "reply error", || message.clone());
            }
            _ => {}
        }
        true
    }
}

fn table(ui: &Ui, r: Rect, f: &Flop, test: &Test, selected: &mut usize) {
    panel(ui, r);
    let b = r.shrink(19.);
    let title = "Change one seat at a time";
    heading(ui, b.min + vec2(0., 13.), title, 20., TEXT);
    right(ui, b.right_top() + vec2(0., 13.), "Net bb", 15., MUTED);
    let cols = [0.278, 0.46, 0.638, 0.817, 0.985];
    let at = |x: f32, y: f32| pos2(b.left() + b.width() * x, b.top() + y);
    label(ui, at(0.015, 56.), "Seat", 14., MUTED);
    for (c, text) in cols
        .into_iter()
        .zip(["Original", "Changed", "Gain", "± SE", "Kept"])
    {
        right(ui, at(c, 56.), text, 14., MUTED);
    }
    readout(ui, b.with_max_y(b.top() + 69.), "reply table", || {
        format!("{title}. Net bb. Choose a seat for details.")
    });
    let pitch = ((b.height() - 149.) / 6.).min(85.);
    for (s, x) in test.seats.iter().enumerate() {
        let y = 73. + (s as f32 + 0.5) * pitch;
        let tile = rect(
            b.left(),
            b.top() + y - pitch / 2. + 3.,
            b.width(),
            pitch - 6.,
        );
        let live = f.live_mask() & (1 << s) != 0;
        let active = *selected == s;
        let response = keyed_button(ui, tile, "", active.then_some(BLUE), ("reply", s));
        let ink = if active {
            INK
        } else if live {
            TEXT
        } else {
            MUTED
        };
        heading(ui, at(0.017, y), SHORT[s], 15., ink);
        let amounts = [
            format!("{:+.3}", x.original.ticks / 2.),
            format!("{:+.3}", x.alternative.ticks / 2.),
            format!("{:+.3}", x.gain.ticks / 2.),
            x.gain
                .standard_error
                .map_or("—".into(), |se| format!("{:.3}", se / 2.)),
            grouped(u64::from(x.kept)),
        ];
        for (c, value) in cols.into_iter().zip(&amounts) {
            right(ui, at(c, y), value, 15., ink);
        }
        response.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                true,
                active,
                format!(
                    "{}. Original {}, changed {}, gain {}, standard error {}, kept {}.",
                    FULL[s], amounts[0], amounts[1], amounts[2], amounts[3], amounts[4]
                ),
            )
        });
        ui.ctx()
            .accesskit_node_builder(response.id, |a| a.set_selected(active));
        if response.clicked() {
            *selected = s;
            ui.ctx().request_discard("Explain this reply");
        }
    }
    let note = "Kept counts deals where the new reply could reach a hand with no fit data. There it uses the original move.";
    let foot = b.with_min_y(b.top() + 79. + 6. * pitch);
    paragraph(ui, foot, note, MUTED);
    readout(ui, foot, "retained moves", || note.into());
}

fn detail(ui: &Ui, r: Rect, f: &Flop, test: &Test, board: &[u8], s: usize) {
    panel(ui, r);
    let b = r.shrink(19.);
    let at = |y| b.min + vec2(0., y);
    for (i, c) in board.iter().copied().enumerate() {
        card(ui, rect(b.left() + i as f32 * 46., b.top(), 41., 58.), c);
    }
    let seat = FULL[s];
    let data = &test.seats[s];
    let live = f.live_mask() & (1 << s) != 0;
    let gain = data.gain.ticks;
    let change = if live {
        format!("Gain   {:+.3} bb", gain / 2.)
    } else {
        format!("Folded   ·   {} bb in", bb(f.committed()[s]))
    };
    heading(ui, at(87.), seat, 22., TEXT);
    heading(ui, at(120.), &change, 19., if live { MINT } else { MUTED });
    let advice = if !live {
        if board.len() == 3 {
            "This seat folded before the flop. Its payment stays in the pot and its cards stay out of the deck."
        } else {
            "This seat folded earlier. Its payment stays in the pot and its cards stay out of the deck."
        }
    } else {
        match data.gain.standard_error {
            Some(e) if gain > 2. * e => {
                "The change earned more against these opponents. A better reply might earn even more."
            }
            Some(e) if gain < -2. * e => {
                "The new reply lost value on fresh cards. It can learn patterns specific to the fit sample."
            }
            _ => "The gap is small or uncertain. This test cannot tell which strategy is stronger.",
        }
    };
    paragraph(ui, b.with_min_y(at(147.).y), advice, TEXT);
    let counts = format!(
        "{} deals to fit   ·   {} to test",
        grouped(u64::from(test.fit.accepted)),
        grouped(u64::from(test.test.accepted))
    );
    heading(ui, at(233.), &counts, 15., TEXT);
    let support = format!(
        "{} test deals used a fallback in the original play.",
        grouped(u64::from(test.fallback))
    );
    paragraph(
        ui,
        b.with_min_y(at(255.).y),
        &support,
        if test.fallback > 0 { GOLD } else { MUTED },
    );
    let note = "All hands count. Only the selected player changes strategy. SE estimates noise in this comparison on fresh cards. A small gain cannot prove equilibrium.";
    paragraph(ui, b.with_min_y(at(324.).y), note, MUTED);
    readout(ui, b, "reply detail", || {
        format!(
            "{:?} {}. {seat}. {change}. {advice} {counts}. {support} {note}",
            f.street(),
            card_names(board)
        )
    });
}
