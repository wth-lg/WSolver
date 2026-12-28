use super::{Panel, Screen, setup::number};
use crate::desktop::{fields, paint::*};
use eframe::egui::{Key, Modifiers, Rect, Ui, pos2};
use wsolver::table::train::TournamentField;

pub(super) fn list<T: ToString>(values: &[T]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Clone)]
pub(super) struct Settings {
    pub(super) outside: String,
    ladder: String,
    pub(super) tickets: bool,
    count: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            outside: String::new(),
            ladder: "60, 40".into(),
            tickets: false,
            count: "2".into(),
        }
    }
}

impl Settings {
    pub(super) fn values(&self, seats: usize) -> Result<(Vec<u32>, Vec<f64>), String> {
        if self.outside.len() > 256 || self.ladder.len() > 256 || self.count.len() > 256 {
            return Err("Use up to 256 bytes per field. Check both prize options.".into());
        }
        let mut outside = Vec::new();
        if !self.outside.trim().is_empty() {
            for value in self.outside.split(',') {
                if seats + outside.len() >= 10 {
                    return Err(format!(
                        "With {seats} dealt, enter at most {} outside stacks.",
                        10 - seats
                    ));
                }
                outside.push(number(value, "Each outside stack", 1, 100)?);
            }
        }
        let n = seats + outside.len();
        let mut payouts = Vec::new();
        if self.tickets {
            let k = number(&self.count, "Ticket count", 1, n as u32)?;
            payouts.resize(k as usize, 1.);
        } else {
            for value in self.ladder.split(',') {
                if payouts.len() == n {
                    return Err(format!("Only {n} players. Enter at most {n} prizes."));
                }
                let prize = number(value, "Each prize", 0, 9999)? as f64;
                if payouts.last().is_some_and(|&prev| prize > prev) {
                    return Err(
                        "List the largest prize first, then equal or smaller prizes.".into(),
                    );
                }
                payouts.push(prize);
            }
        }
        Ok((outside, payouts))
    }

    pub(super) fn build(&self, stacks: &[u32]) -> Result<TournamentField, String> {
        let (outside, payouts) = self.values(stacks.len())?;
        TournamentField::new(stacks, &outside, &payouts)
    }

    pub(super) fn awards(&self, payouts: &[f64]) -> String {
        let pool = payouts.iter().sum::<f64>();
        let ladder = list(payouts);
        if self.tickets {
            format!("Qualifying places  {pool}   ·   One ticket each")
        } else if ladder.len() <= 28 {
            format!("Prize pool  {pool}   ·   Payouts  {ladder}")
        } else {
            format!("Prize pool  {pool}   ·   {} places listed", payouts.len())
        }
    }
}

impl Panel {
    pub(super) fn tournament(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) {
        let ui = &mut ui.new_child(
            eframe::egui::UiBuilder::new()
                .id_salt("field editor")
                .max_rect(area.union(row)),
        );
        let d = self.edit_field.as_mut().unwrap();
        heading(ui, row.left_center(), "Tournament field", 21., TEXT);
        right(
            ui,
            row.right_center(),
            "Escape to cancel   ·   Solve game retrains from the blinds",
            15.,
            MUTED,
        );
        let a = area.with_max_x(area.center().x - gap / 2.);
        let b = area.with_min_x(area.center().x + gap / 2.);
        panel(ui, a);
        panel(ui, b);
        let a = a.shrink(22.);
        let b = b.shrink(22.);
        let x = a.left();
        let y = a.top();
        let seats = self.draft.seats;
        heading(
            ui,
            pos2(x, y + 14.),
            format!("{seats} dealt   ·   Before blinds"),
            20.,
            TEXT,
        );
        match self.draft.stacks() {
            Ok(stacks) => label(
                ui,
                pos2(x, y + 56.),
                format!("Chips in seat order   {}", list(&stacks)),
                16.,
                MINT,
            ),
            Err(_) => label(
                ui,
                pos2(x, y + 56.),
                "Check starting stacks in Edit game.",
                15.,
                CORAL,
            ),
        }
        paragraph(
            ui,
            a.with_min_y(y + 83.),
            "Edit game sets the stacks and hands. The small blind posts 1 and the big blind posts 2. Folded players stay in the field.",
            MUTED,
        );
        heading(ui, pos2(x, y + 162.), "Outside stacks", 19., TEXT);
        fields::input(
            ui,
            rect(x, y + 187., a.width(), 38.),
            "Outside stacks",
            &mut d.outside,
            false,
        );
        paragraph(
            ui,
            a.with_min_y(y + 241.),
            format!(
                "Enter up to {} stacks of 1–100 chips, separated by commas. Try 7, 12. Leave blank for this table alone.",
                10 - seats
            ),
            MUTED,
        );
        paragraph(
            ui,
            a.with_min_y(y + 307.),
            "Outside players sit out this hand. Their chips stay fixed, but what they can expect to win can change. Play at other tables is excluded.",
            BLUE,
        );
        let x = b.left();
        heading(ui, pos2(x, y + 14.), "What do players win?", 20., TEXT);
        let w = (b.width() - 10.) / 2.;
        for (tickets, title, offset) in [
            (false, "Prize ladder", 0.),
            (true, "Equal tickets", w + 10.),
        ] {
            if button(
                ui,
                rect(x + offset, y + 42., w, 36.),
                title,
                (d.tickets == tickets).then_some(BLUE),
            ) {
                d.tickets = tickets;
            }
        }
        let (title, value, hint) = if d.tickets {
            (
                "Qualifying places",
                &mut d.count,
                "One equal ticket per qualifying place. Expected tickets give the chance of qualifying. Tied places use a fair draw.",
            )
        } else {
            (
                "Prizes from first place down",
                &mut d.ladder,
                "Use whole prizes from 0 to 9999, highest first, separated by commas. Unlisted places pay zero.",
            )
        };
        label(ui, pos2(x, y + 109.), title, 15., TEXT);
        fields::input(ui, rect(x, y + 128., b.width(), 38.), title, value, false);
        paragraph(ui, b.with_min_y(y + 182.), hint, MUTED);
        paragraph(
            ui,
            b.with_min_y(y + 247.),
            "When players bust together, larger starting stacks finish higher. Equal stacks share the tied prizes. ICM values all remaining stacks together.",
            MUTED,
        );
        let valid = match d.values(seats) {
            Ok((outside, payouts)) => {
                heading(
                    ui,
                    pos2(x, y + 335.),
                    format!(
                        "{} players   ·   {} outside",
                        seats + outside.len(),
                        outside.len()
                    ),
                    17.,
                    MINT,
                );
                label(ui, pos2(x, y + 363.), d.awards(&payouts), 15., TEXT);
                true
            }
            Err(error) => {
                paragraph(ui, b.with_min_y(y + 328.), error, CORAL);
                false
            }
        };
        let y = b.bottom() - 40.;
        if button(ui, rect(x, y, 116., 40.), "Cancel", None)
            || (ui.is_enabled()
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            self.edit_field = None;
        } else if valid
            && button(
                ui,
                rect(b.right() - 162., y, 162., 40.),
                "Apply field",
                Some(MINT),
            )
        {
            self.draft.field = self.edit_field.take().unwrap();
            self.screen = Screen::Edited;
        } else {
            return;
        }
        ui.ctx().request_discard("Return to table setup");
    }
}
