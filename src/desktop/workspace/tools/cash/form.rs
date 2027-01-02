use super::{Screen, StudyDraft, fields};
use crate::desktop::{
    model::{Compact, Setup, schedule_name},
    paint::*,
};
use eframe::egui::*;
use wsolver::postflop::sharing::Mode;

impl StudyDraft {
    pub(super) fn edit(&mut self, ui: &mut Ui, r: Rect, study: &Setup) -> Result<bool, String> {
        let x = r.left();
        let w = r.width();
        let step = (w + 6.) / 3.;
        let extra = (r.height() - 524.).clamp(0., 180.) / 10.;
        let mut y = r.top();
        heading(ui, pos2(x, y + 15.), "Starting spot", 17., TEXT);
        let copy = rect(r.right() - 106., y, 106., 31.);
        let mut changed = false;
        if button(
            ui,
            copy,
            "Copy Study",
            (self.source == "Study copy").then_some(BLUE),
        ) {
            *self = Self::copy(study).map_err(|e| format!("Study not copied. {e}"))?;
            changed = true;
        }
        y += 40. + extra;
        for (i, name) in ["Flop", "Turn", "River"].into_iter().enumerate() {
            let tile = rect(x + i as f32 * step, y, step - 6., 31.);
            if button(ui, tile, name, (self.source == name).then_some(BLUE)) {
                *self = Self::example(name);
                changed = true;
            }
        }
        y += 41. + extra;
        paragraph(
            ui,
            r.with_min_y(y),
            "Copy the Study draft or try an example. Start the street fresh without locks or prior actions.",
            MUTED,
        );
        y += 72. + extra;

        let half = (w - 10.) / 2.;
        let mut field = |x: f32, y: f32, title, value: &mut String| {
            label(ui, pos2(x, y), title, 13., MUTED);
            changed |= fields::input(ui, rect(x, y + 12., half, 30.), title, value, false);
            ui.ctx()
                .accesskit_node_builder(ui.make_persistent_id(title), |node| node.set_label(title));
            if value.len() > 48 {
                *value = String::new();
                return Err(format!("{title} was cleared. Use at most 48 bytes."));
            }
            Ok(())
        };
        let right_x = x + half + 10.;
        let opt = &mut self.options;
        field(x, y, "Rake (%)", &mut opt.rate)?;
        field(right_x, y, "Cap (bb) · optional", &mut opt.cap)?;
        y += 56. + extra;
        field(x, y, "Target (% pot)", &mut opt.target)?;
        field(right_x, y, "Max rounds", &mut opt.rounds)?;
        y += 56. + extra;
        field(x, y, "Limit (MiB)", &mut self.memory)?;
        label(ui, pos2(right_x, y), "Per run", 13., MUTED);
        label(
            ui,
            pos2(right_x, y + 27.),
            format!("{} s limit", self.setup.limits.max_seconds),
            15.,
            TEXT,
        );
        y += 62. + extra;
        heading(ui, pos2(x, y), "Compact  ·  f32", 15., TEXT);
        right(
            ui,
            pos2(r.right(), y),
            schedule_name(self.method.schedule()),
            14.,
            MINT,
        );
        y += 18.;
        use Compact::*;
        for (i, method) in [
            Stock, Hs15, Hs30, CfrPlus, DcfrPlus, Dcfr, PcfrPlus, PdcfrPlus, Half,
        ]
        .into_iter()
        .enumerate()
        {
            let tile = rect(
                x + (i % 3) as f32 * step,
                y + (i / 3) as f32 * (35. + extra),
                step - 6.,
                30. + extra,
            );
            let active = method == self.method;
            if button(
                ui,
                tile,
                schedule_name(method.schedule()),
                active.then_some(MINT),
            ) && !active
            {
                self.method = method;
                changed = true;
            }
        }
        if changed {
            ui.ctx().request_discard("Update cash inputs");
        }
        let mode = if self.setup.limits.isomorphism {
            "Share suits if possible"
        } else {
            "Physical deals"
        };
        label(ui, pos2(x, r.bottom() - 65.), mode, 13., MUTED);
        Ok(changed)
    }

    pub(super) fn preview(&self, ui: &Ui, r: Rect, screen: &Screen) {
        let setup = &self.setup;
        let cards = setup.cards().expect("checked cash board");
        let street = ["Flop", "Turn", "River"][cards.len() - 3];
        let title = if self.source == "Study copy" {
            "Study copy"
        } else {
            "Example"
        };
        heading(
            ui,
            r.min + vec2(0., 10.),
            format!("{title}  ·  {street}"),
            16.,
            TEXT,
        );
        let w = ((r.width() - 20.) / 5.).min(44.);
        for (i, c) in cards.into_iter().enumerate() {
            card(
                ui,
                rect(r.left() + i as f32 * (w + 5.), r.top() + 29., w, w * 1.36),
                c,
            );
        }
        let y = r.top() + w * 1.36 + 40.;
        paragraph(
            ui,
            r.with_min_y(y),
            format!(
                "Pot {} bb  ·  Stack {} bb",
                setup.pot.trim(),
                setup.stack.trim()
            ),
            TEXT,
        );
        let rest = r.with_min_y(y + 35.);
        if let Screen::Ready(pair) = screen
            && let Some(s) = &pair.compact
        {
            let mode = if s.mode == Mode::Suits {
                "Shared suits"
            } else {
                "Physical"
            };
            for (i, (label_text, value)) in [
                ("Runouts", mode.to_string()),
                ("Learned bytes", s.learned.to_string()),
                ("Estimated bytes", s.estimate.to_string()),
            ]
            .into_iter()
            .enumerate()
            {
                let y = rest.top() + 9. + i as f32 * 18.;
                label(ui, pos2(r.left(), y), label_text, 13., MUTED);
                right(ui, pos2(r.right(), y), value, 13., MINT);
            }
        } else {
            paragraph(
                ui,
                rest,
                "Take the rate on the pot plus matched bets, even on folds. Split ties after rake.",
                GOLD,
            );
        }
    }

    pub(super) fn guide(&self, ui: &mut Ui, r: Rect) {
        let p = r.min;
        heading(ui, p + vec2(0., 12.), "Starting ranges", 17., TEXT);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt("cash ranges")
                .max_rect(r.with_min_y(p.y + 36.).with_max_y(r.bottom() - 140.)),
        );
        ScrollArea::vertical().show(&mut child, |ui| {
            for (name, text) in [("OOP", &self.setup.oop), ("IP", &self.setup.ip)] {
                let text = if text.len() > fields::INLINE_BYTES {
                    "Large range · all weights included"
                } else {
                    text
                };
                ui.horizontal_top(|ui| {
                    ui.colored_label(MINT, RichText::new(name).strong().size(15.));
                    ui.add(Label::new(RichText::new(text).size(15.)).wrap());
                });
                ui.add_space(6.);
            }
        });
        let y = r.bottom() - 120.;
        heading(ui, pos2(r.left(), y), "Follow a decision", 16., MINT);
        paragraph(
            ui,
            r.with_min_y(y + 20.),
            "Next browses this street. EV includes later cards and bets. The estimate covers one solver and both reports. Process memory can be higher.\n\nA copy keeps ranges, sizes and time limit. Native starts on Compact Stock. Study stays unchanged. Leave the cap blank for no limit.",
            TEXT,
        );
    }
}
