use super::super::{
    INVALID, Setup, Study,
    practice::{cards, repeating},
};
use super::{Comparison, values};
use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Clone, Copy)]
pub(super) struct Board {
    pub(super) row: usize,
    pub(super) cards: [u8; 3],
}

impl Comparison {
    pub(in super::super) fn back(&mut self, ui: &Ui) -> bool {
        if let Some(board) = self.detail.take() {
            self.return_to = Some(board.row);
            ui.ctx().request_discard("Return to saved flops");
            true
        } else if self.session.as_mut().is_some_and(|s| s.cancel_retry(ui)) {
            true
        } else if self.session.take().is_some() {
            self.focus = true;
            ui.ctx().request_discard("Return from practice");
            true
        } else {
            self.dismiss(ui)
        }
    }

    /// Bind both the editor line and navigation entry to the measured decision.
    pub(in super::super) fn enter(
        &mut self,
        i: usize,
        (setup, study): &mut (Setup, Study),
    ) -> Result<(), &'static str> {
        let board = self.detail.ok_or(INVALID)?;
        let expected = &self.data.decisions()[self.paths[self.active]];
        let node = study
            .solved
            .tree()
            .decision(&expected.line)
            .map_err(|_| INVALID)?;
        if i != board.row
            || study.board != board.cards
            || node.player != expected.player
            || node.choices.len() != expected.choices.len()
            || node
                .choices
                .iter()
                .zip(&expected.choices)
                .any(|(a, b)| a.key != b.key || a.action != b.action)
            || study.decisions[node.index].hands.is_empty()
        {
            return Err(INVALID);
        }
        setup.line.clone_from(&expected.line);
        study.entry = node.index;
        self.return_to = Some(i);
        self.detail = None;
        Ok(())
    }

    pub(in super::super) fn preview(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        loading: bool,
        error: Option<&str>,
    ) -> Option<usize> {
        let board = self.detail?;
        let p = r.min;
        let at = |x, y| p + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        let report = self
            .data
            .report(self.paths[self.active], |f| self.filters.current.matches(f))
            .expect("checked path");
        let row = report
            .rows
            .iter()
            .find(|r| r.flop.cards.iter().all(|c| board.cards.contains(c)))
            .expect("selected board");
        let (frequency, ev) = values(row).expect("measured row");
        let m = row.measurement.as_ref().unwrap();
        let reach = row.line_probability.unwrap();
        let joint = row.flop.probability * reach;
        let count = report.rows.iter().filter_map(values).count();
        let contribution = self.order.weight(count, joint / report.reached_mass);
        let back = button_response(ui, area(692., 0., 198., 40.), "Back to comparison", None);
        back.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Back to comparison"));
        if std::mem::take(&mut self.focus) {
            back.request_focus();
        }
        if back.clicked() && !repeating(ui) {
            ui.close();
            return None;
        }
        heading(ui, at(0., 20.), "Inside this flop", 26., TEXT);
        let name = self.filters.label();
        label(ui, at(214., 20.), &name, 15., MUTED);
        readout(ui, area(0., 0., 679., 40.), "inside title", || {
            format!("Inside this flop. {name}")
        });
        let (a, ac) = action(&report.actions[0].1, 0);
        let (b, bc) = action(&report.actions[1].1, 1);
        let seat = if report.player == 1 {
            "Button"
        } else {
            self.first()
        };
        let bet = self.pot / 2.;
        let blind = self.first();
        let line = match self.active {
            0 => format!("{blind} bets {bet} bb. Button to act."),
            1 => format!("{blind} acts first on the flop."),
            2 => format!("{blind} checks. Button to act."),
            _ => format!("{blind} checks. Button bets {bet} bb."),
        };
        let info = format!(
            "Pot started at {} bb   ·   No raises   ·   No rake",
            self.pot
        );
        let left = area(0., 66., 425., 373.);
        let right_box = area(447., 66., 443., 373.);
        ui.painter().rect_filled(left, 12, WELL);
        ui.painter().rect_filled(right_box, 12, WELL);
        cards(ui, at(22., 86.), &board.cards, 57.);
        heading(ui, at(22., 195.), &line, 18., TEXT);
        label(ui, at(22., 225.), &info, 15., MUTED);
        let mut text = format!("{}. {line} {info}.", card_names(&board.cards));
        for (y, caption, value, c) in [
            (274., a, format!("{:.2}%", 100. * (1. - frequency)), ac),
            (
                318.,
                format!("{b} bb"),
                format!("{:.2}%", frequency * 100.),
                bc,
            ),
            (
                402.,
                format!("{seat} EV from flop start"),
                format!("{ev:.3} bb"),
                TEXT,
            ),
        ] {
            heading(ui, at(22., y), &caption, 16., c);
            right(ui, at(402., y), &value, 18., c);
            text += &format!(" {caption} {value}.");
        }
        let strip = area(22., 351., 380., 10.);
        ui.painter().rect_filled(strip, 3, ac);
        ui.painter().rect_filled(
            strip.with_min_x(strip.right() - strip.width() * frequency as f32),
            3,
            bc,
        );
        readout(ui, left, "inside strategy", || text.clone());

        let title = if self.order.equal {
            "Equal weight for every flop"
        } else {
            "How this weight is calculated"
        };
        heading(ui, at(470., 102.), title, 19., TEXT);
        let mut explain = title.to_owned();
        for (y, k, v) in [
            (153., "Chance with these ranges", row.flop.probability),
            (194., "Reach on this flop", reach),
            (235., "Chance of both", joint),
            (276., "Total across measured flops", report.reached_mass),
        ] {
            let value = if v >= 0.001 {
                format!("{:.2}%", v * 100.)
            } else {
                format!("{:.8}%", v * 100.)
            };
            label(ui, at(470., y), k, 15., MUTED);
            right(ui, at(867., y), &value, 16., TEXT);
            explain += &format!(". {k} {value}");
        }
        let share = format!("{:.2}%", 100. * contribution);
        heading(ui, at(470., 334.), "Weight in average", 19., TEXT);
        right(ui, at(867., 334.), &share, 24., MINT);
        let equal = format!(
            "Each of the {count} measured flops gets the same share. Switch to By reach to weight by flop chance and reach."
        );
        let why = if self.order.equal {
            &equal
        } else {
            "Multiply flop chance by reach. Divide by the total for this decision on the measured flops in your filter."
        };
        paragraph(ui, area(470., 369., 401., 64.), why, MUTED);
        readout(ui, right_box, "weight math", || {
            format!("{explain}. Weight {share}. {why}")
        });
        let assumption = if self.family.is_some() {
            "Assumed ranges. No inference from folded cards."
        } else {
            "The preflop chart assumes a checkdown."
        };
        let quality = format!(
            "{} rounds  ·  Gap {:.4}% of the pot  ·  {assumption}",
            m.iterations, m.gap_pct
        );
        label(ui, at(0., 471.), &quality, 16., MUTED);
        let note = if loading {
            "Opening the saved decision…"
        } else {
            error.unwrap_or("Opening replaces your Study, including unsaved edits.\nTo return, open Library and choose Ready cash.")
        };
        paragraph(
            ui,
            area(0., 529., 640., 64.),
            note,
            if error.is_some() { CORAL } else { GOLD },
        );
        readout(ui, area(0., 450., 649., 142.), "study note", || {
            format!("{quality} {note}")
        });
        if !loading
            && button(ui, area(673., 526., 217., 52.), "Replace Study", Some(MINT))
            && !repeating(ui)
        {
            return Some(board.row);
        }
        None
    }
}
