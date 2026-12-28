use super::*;
use crate::desktop::limits::memory;
use wsolver::{Stop, postflop::SessionStop};

fn background(ui: &Ui, title: &str) -> Rect {
    let area = ui.max_rect();
    ui.painter().rect_filled(area, 0, BG);
    let card = Rect::from_center_size(area.center(), vec2(650., 476.));
    panel(ui, card);
    let r = card.shrink(28.);
    heading(ui, r.min + vec2(0., 14.), title, 24., TEXT);
    right(
        ui,
        r.min + vec2(r.width(), 14.),
        "Compact  ·  Stock",
        15.,
        MINT,
    );
    label(
        ui,
        r.min + vec2(0., 48.),
        "One private save on this Mac. Reopen it with the same app build.",
        14.,
        MUTED,
    );
    r
}

fn escape(ui: &Ui) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

pub(in crate::desktop::live) fn loading(ui: &Ui) -> bool {
    let r = background(ui, "Reopening progress");
    paragraph(
        ui,
        r.with_min_y(r.top() + 98.),
        "Waiting for Study to close, then checking memory and restoring the measured strategy. The saved file stays in place.",
        TEXT,
    );
    button(
        ui,
        rect(r.left(), r.bottom() - 40., 150., 40.),
        "Cancel reopen",
        None,
    ) || escape(ui)
}

fn short(text: &str) -> String {
    let mut chars = text.trim().chars();
    let mut s: String = chars
        .by_ref()
        .take(48)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if chars.next().is_some() {
        s.push('…');
    }
    s
}

impl Review {
    fn show(&self, ui: &Ui, r: Rect) {
        ui.painter().rect_filled(r, 10, WELL);
        let x = r.left() + 18.;
        let y = r.top();
        let (setup, tree) = match &self.original {
            Ok(setup) => setup,
            Err(error) => {
                paragraph(ui, r.shrink(18.), error, GOLD);
                return;
            }
        };
        let info = self.entry.info().unwrap();
        let status = match info.stopped {
            SessionStop::Paused => "Paused",
            SessionStop::Stopped(Stop::Target) => "Target met",
            _ => "Round limit",
        };
        let spot = tree.spot();
        let board = setup.board.split_whitespace().collect::<Vec<_>>().join(" ");
        heading(ui, pos2(x, y + 25.), board, 19., TEXT);
        let round = format!("{status}  ·  Round {} / {}", info.round, info.cap);
        right(ui, pos2(r.right() - 18., y + 25.), round, 16., MINT);

        let row = |dy, text, color| label(ui, pos2(x, y + dy), text, 14., color);
        let pot = chips(spot.pot);
        let stack = chips(spot.stack);
        let line = if setup.line.is_empty() {
            "Street start".into()
        } else {
            short(&setup.line.join(" → "))
        };
        row(
            56.,
            format!("Pot {pot} bb   ·   {stack} bb behind   ·   {line}"),
            TEXT,
        );
        for (name, range, dy) in [("OOP", &setup.oop, 83.), ("IP", &setup.ip, 106.)] {
            label(ui, pos2(x, y + dy), name, 14., MUTED);
            label(ui, pos2(x + 48., y + dy), short(range), 14., TEXT);
        }

        let gap = view::percent(info.gap_pct);
        let goal = chips(info.target);
        let clock = format!(
            "{:.3} / {} s active",
            info.active_seconds, setup.limits.max_seconds
        );
        row(
            139.,
            format!("Gap {gap}   ·   Target {goal}%   ·   {clock}"),
            TEXT,
        );
        let file = memory(info.bytes as f64 / 1048576.);
        let live = memory(info.live_bytes as f64 / 1048576.);
        row(
            166.,
            format!(
                "File {file}   ·   Live estimate {live}   ·   {} MiB limit",
                info.max_memory_mb
            ),
            MUTED,
        );
    }
}

impl Panel {
    pub(super) fn draw(
        &self,
        ui: &mut Ui,
        setup: &Setup,
        incoming: Option<Progress>,
    ) -> Option<Choice> {
        let title = match &self.state {
            ConfirmDelete(_) => "Delete saved progress?",
            _ if self.saving => "Save progress",
            _ => "Saved progress",
        };
        let r = background(ui, title);
        let x = r.left();
        let y = r.top();
        let at = |dy, h| rect(x, y + dy, r.width(), h);
        let bottom = r.bottom() - 40.;
        if matches!(self.state, Deleting(_)) {
            label(ui, pos2(x, y + 110.), "Deleting saved progress…", 16., TEXT);
            return None;
        }
        let back = if matches!(self.state, Saving(_)) {
            "Cancel save"
        } else {
            "Back"
        };
        if button(ui, rect(x, bottom, 122., 40.), back, None) || escape(ui) {
            return Some(Choice::Back);
        }
        let action = rect(r.right() - 176., bottom, 176., 40.);
        let details = at(79., 190.);
        let note = at(287., 77.);
        match &self.state {
            Deleting(_) => unreachable!(),
            Checking(_) => label(ui, pos2(x, y + 110.), "Checking this Mac…", 16., TEXT),
            Saving(_) => paragraph(
                ui,
                details,
                "Saving the measured strategy. The previous save stays in place until the new file is complete.",
                TEXT,
            ),
            Notice(Ok(text)) => paragraph(ui, details, text, MINT),
            Notice(Err(error)) => paragraph(ui, details, error, GOLD),
            ConfirmDelete(review) => {
                review.show(ui, details);
                paragraph(
                    ui,
                    note,
                    "This permanently removes the private save. Your open Study and saved solutions stay as they are.",
                    GOLD,
                );
                if button(ui, action, "Delete permanently", Some(GOLD)) {
                    return Some(Choice::Remove);
                }
            }
            Ready(review) => {
                if let Some(saved) = review {
                    saved.show(ui, details);
                    if button(
                        ui,
                        rect(x + 138., bottom, 164., 40.),
                        "Delete progress…",
                        None,
                    ) {
                        return Some(Choice::Remove);
                    }
                    if saved.original.is_err() {
                        paragraph(
                            ui,
                            note,
                            "You can keep this file or delete it to free the slot.",
                            MUTED,
                        );
                        return None;
                    }
                } else if !self.saving {
                    heading(ui, pos2(x, y + 113.), "No saved progress yet", 20., TEXT);
                    paragraph(
                        ui,
                        at(143., 135.),
                        "Choose Compact solver and Stock in Solve settings, then Start live. Choose Pause or open Refine live after a result. Use Save progress at round 1 or a multiple of 10 before time runs out.",
                        TEXT,
                    );
                    return None;
                }
                if let Some(p) = incoming {
                    let board = setup.board.split_whitespace().collect::<Vec<_>>().join(" ");
                    let text = format!(
                        "Save {board} at round {} of {}  ·  Gap {}",
                        p.iterations,
                        setup.limits.max_iterations,
                        view::percent(p.exploitability_pct)
                    );
                    let name = if review.is_some() {
                        paragraph(
                            ui,
                            note,
                            format!(
                                "{text}\nThis replaces the save above. Earlier progress cannot be recovered."
                            ),
                            GOLD,
                        );
                        "Replace save"
                    } else {
                        heading(
                            ui,
                            pos2(x, y + 116.),
                            "Save this round for later",
                            19.,
                            TEXT,
                        );
                        paragraph(ui, at(150., 90.), text, TEXT);
                        paragraph(
                            ui,
                            note,
                            "Saving keeps the learned strategy and remaining time. You can keep working. Later rounds are saved only when you choose Save progress again.",
                            MUTED,
                        );
                        "Save on this Mac"
                    };
                    if button(ui, action, name, Some(MINT)) {
                        return Some(Choice::Save);
                    }
                } else if !self.saving {
                    paragraph(
                        ui,
                        note,
                        "Replace Study closes the current result and discards unsaved edits before loading. The file stays here. Loading uses part of the remaining time.",
                        GOLD,
                    );
                    if button(ui, action, "Replace Study", Some(MINT)) {
                        return Some(Choice::Load);
                    }
                }
            }
        }
        None
    }
}
