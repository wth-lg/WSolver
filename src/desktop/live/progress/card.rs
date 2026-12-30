use super::*;
use crate::desktop::limits::memory;
use wsolver::{Stop, postflop::SessionStop};

fn announce(ui: &Ui, area: Rect, text: &str) {
    let status = ui.interact(
        area,
        ui.make_persistent_id(("study summary", area.top().to_bits())),
        Sense::hover(),
    );
    status.widget_info(|| WidgetInfo::labeled(Role::Status, true, text));
    ui.ctx()
        .accesskit_node_builder(status.id, |node| node.set_live(accesskit::Live::Polite));
}

fn message(ui: &Ui, area: Rect, text: impl ToString, color: Color32) {
    let text = text.to_string();
    paragraph(ui, area, &text, color);
    announce(ui, area, &text);
}

fn background(ui: &mut Ui, title: &str, subtitle: &str, size: Vec2, method: Option<&str>) -> Rect {
    let area = ui.max_rect();
    ui.painter().rect_filled(area, 0, BG);
    let card = Rect::from_center_size(area.center(), size);
    panel(ui, card);
    let r = card.shrink(28.);
    heading(ui, r.min + vec2(0., 14.), title, 24., TEXT);
    let badge = method.map_or_else(
        || "Compact solver".to_owned(),
        |m| format!("Compact  ·  {m}"),
    );
    announce(
        ui,
        r.with_max_y(r.top() + 27.),
        &format!("{title}. {badge}"),
    );
    right(ui, r.min + vec2(r.width(), 14.), badge, 15., MINT);
    crate::desktop::saved::row_label(
        ui,
        rect(r.left(), r.top() + 34., r.width(), 28.),
        RichText::new(subtitle).size(14.).color(MUTED),
    );
    r
}

fn escape(ui: &Ui) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

pub(in crate::desktop::live) fn loading(ui: &mut Ui) -> bool {
    let r = background(
        ui,
        "Reopening progress",
        "Private study on this Mac",
        vec2(650., 476.),
        None,
    );
    message(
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

fn title_input(ui: &mut Ui, r: Rect, value: &mut String, fallback: &str) {
    label(ui, r.left_center(), "Study name", 14., TEXT);
    let edit = r.with_min_x(r.left() + 110.);
    ui.painter().rect_filled(edit, 8, WELL);
    let field = ui.put(
        edit.shrink2(vec2(10., 4.)),
        TextEdit::singleline(value)
            .id(ui.make_persistent_id("live stock study name"))
            .hint_text(fallback)
            .char_limit(64)
            .font(FontId::proportional(15.))
            .frame(Frame::NONE)
            .margin(0)
            .align(Align2::LEFT_CENTER)
            .desired_width(edit.width() - 20.),
    );
    ui.ctx()
        .accesskit_node_builder(field.id, |node| node.set_label("Study name"));
    outline(
        ui,
        edit,
        8,
        if field.has_focus() {
            MINT
        } else if field.hovered() {
            MUTED
        } else {
            LINE
        },
    );
}

impl Review {
    fn name(&self) -> Option<&str> {
        self.original
            .as_ref()
            .ok()
            .map(|(name, _, _)| name.as_str())
    }

    fn inspect_only(&self) -> bool {
        match (&self.original, self.entry.info()) {
            (Ok((_, setup, _)), Ok(m)) => view::at_limit(setup, m.round) || m.gap_pct <= 0.,
            _ => false,
        }
    }

    fn show(&self, ui: &Ui, r: Rect) {
        ui.painter().rect_filled(r, 10, WELL);
        let x = r.left() + 18.;
        let y = r.top();
        let (_, setup, tree) = match &self.original {
            Ok(setup) => setup,
            Err(error) => {
                message(ui, r.shrink(18.), error, GOLD);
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
        let method = schedule_name(info.method);
        let board = setup.board.split_whitespace().collect::<Vec<_>>().join(" ");
        heading(ui, pos2(x, y + 25.), &board, 19., TEXT);
        let round = format!("{status}  ·  Round {} / {}", info.round, info.cap);
        right(ui, pos2(r.right() - 18., y + 25.), &round, 16., MINT);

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
        let goal = view::target_text(info.target);
        let clock = if info.active_seconds < 0.001 {
            format!("<1 ms active   ·   {} s total", setup.limits.max_seconds)
        } else {
            format!(
                "{:.3} / {} s active",
                info.active_seconds, setup.limits.max_seconds
            )
        };
        row(
            139.,
            format!("Gap {gap}   ·   Target {goal}%   ·   {clock}"),
            TEXT,
        );
        let file = memory(info.bytes as f64 / 1048576.);
        let live = memory(info.live_bytes as f64 / 1048576.);
        announce(
            ui,
            r,
            &format!(
                "{method}. {board}. {round}. Pot {pot} bb. {stack} bb behind. {line}. Out of position {}. In position {}. Gap {gap}. Target {goal}%. {clock}. File {file}. Live estimate {live}. Limit {} MiB.",
                short(&setup.oop),
                short(&setup.ip),
                info.max_memory_mb
            ),
        );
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
        &mut self,
        ui: &mut Ui,
        setup: &Setup,
        incoming: Option<Progress>,
    ) -> Option<Choice> {
        let title = match &self.state {
            Listing(_) if self.saving => "Where should we save?",
            Listing(_) => "Your live studies",
            ConfirmDelete(_) => "Delete saved progress?",
            ConfirmExample => "Start a live example?",
            Ready(Some(_)) if self.saving => "Replace saved progress?",
            _ if self.saving => "Save progress",
            _ => "Saved progress",
        };
        let summary;
        let subtitle = match &self.state {
            Listing(shelf) => {
                summary = shelf.subtitle(self.saving);
                Some(summary.as_str())
            }
            Ready(Some(review)) | ConfirmDelete(review) => {
                summary = format!(
                    "Study {}   ·   {}",
                    self.slot.number(),
                    review.name().unwrap_or("Unavailable")
                );
                Some(summary.as_str())
            }
            _ => None,
        }
        .unwrap_or("Private study on this Mac. Reopen with a compatible version of WSolver.");
        let size = match &self.state {
            Listing(shelf) => shelf.size(),
            _ => vec2(650., 476.),
        };
        let incoming_method = setup
            .limits
            .compact
            .map(|choice| schedule_name(choice.schedule()));
        let method = match &self.state {
            Ready(Some(review)) | ConfirmDelete(review) => {
                review.entry.info().ok().map(|i| schedule_name(i.method))
            }
            ConfirmExample => Some("Stock"),
            _ if self.saving => incoming_method,
            _ => None,
        };
        let r = background(ui, title, subtitle, size, method);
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
            return Some(if self.browsing && matches!(self.state, Ready(_)) {
                Choice::Browse
            } else {
                Choice::Back
            });
        }
        let action = rect(r.right() - 176., bottom, 176., 40.);
        let details = at(79., 190.);
        let note = at(287., 77.);
        match &self.state {
            Deleting(_) => unreachable!(),
            ConfirmExample | Ready(None) if !self.saving && !self.browsing => {
                let confirm = matches!(self.state, ConfirmExample);
                let title = if confirm {
                    "Would you call with queens?"
                } else {
                    "No saved progress yet"
                };
                let head = at(75., 34.);
                heading(ui, head.left_center(), title, 20., TEXT);
                announce(ui, head, title);
                if confirm {
                    let (board, queens) = crate::desktop::library::first::cards();
                    let cards = at(122., 90.);
                    ui.painter().rect_filled(cards, 12, WELL);
                    for (i, c) in board.iter().chain(&queens).enumerate() {
                        let offset = if i < 5 { 18. } else { 183. };
                        card(
                            ui,
                            rect(x + offset + 57. * i as f32, y + 133., 50., 67.),
                            *c,
                        );
                    }
                    label(ui, pos2(x + 343., y + 166.), "You hold", 15., MUTED);
                    announce(
                        ui,
                        cards,
                        &format!(
                            "Board {}. You hold {}.",
                            card_names(board),
                            card_names(&queens)
                        ),
                    );
                    message(
                        ui,
                        at(226., 58.),
                        "Face a 10 bb bet with 20 bb in the pot. Stop after one round to try saving. The first estimate is too early to rely on.",
                        TEXT,
                    );
                    message(
                        ui,
                        note,
                        "Start example closes your current Study and discards unsaved edits. Saved studies stay on this Mac.",
                        GOLD,
                    );
                } else {
                    message(
                        ui,
                        at(119., 66.),
                        "Save the strategy as it learns. Continue later from the same round, with the time you have left.",
                        TEXT,
                    );
                    let sample = at(184., 98.);
                    ui.painter().rect_filled(sample, 12, WELL);
                    let steps = "Try a river with pocket queens";
                    heading(ui, sample.min + vec2(18., 25.), steps, 17., MINT);
                    announce(ui, sample.with_max_y(sample.top() + 39.), steps);
                    message(
                        ui,
                        sample.shrink(18.).with_min_y(sample.top() + 44.),
                        "After one round, choose Refine live → Save progress. Give it a name and choose Save on this Mac.",
                        TEXT,
                    );
                    message(
                        ui,
                        note,
                        "For your own hand, pick any method under Compact solver and choose Start live. Save at round 1 or a multiple of 10 before time runs out.",
                        MUTED,
                    );
                }
                return button(
                    ui,
                    action,
                    if confirm {
                        "Start example"
                    } else {
                        "Try one round"
                    },
                    Some(MINT),
                )
                .then_some(Choice::Example);
            }
            ConfirmExample => unreachable!(),
            Listing(shelf) => return shelf.draw(ui, r, self.saving),
            Checking(_) => label(ui, pos2(x, y + 110.), "Checking this Mac…", 16., TEXT),
            Saving(_) => message(
                ui,
                details,
                "Saving the measured strategy. The previous save stays in place until the new file is complete.",
                TEXT,
            ),
            Notice(Ok(text)) => message(ui, details, text, MINT),
            Notice(Err(error)) => message(ui, details, error, GOLD),
            ConfirmDelete(review) => {
                review.show(ui, details);
                message(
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
                        message(
                            ui,
                            note,
                            "You can keep this file or delete it to free the slot.",
                            MUTED,
                        );
                        return None;
                    }
                } else if !self.saving {
                    message(
                        ui,
                        details,
                        "This study is no longer here. Go back to check the list again.",
                        MUTED,
                    );
                    return None;
                }
                if let Some(p) = incoming {
                    let board = setup.board.split_whitespace().collect::<Vec<_>>().join(" ");
                    let text = format!(
                        "{}   ·   {board}   ·   Round {} of {}   ·   Gap {}",
                        incoming_method.unwrap_or("Compact"),
                        p.iterations,
                        setup.limits.max_iterations,
                        view::percent(p.exploitability_pct)
                    );
                    let (top, name) = if review.is_some() {
                        (278., "Replace save")
                    } else {
                        heading(
                            ui,
                            pos2(x, y + 116.),
                            "Save this round for later",
                            19.,
                            TEXT,
                        );
                        message(ui, at(150., 60.), &text, TEXT);
                        (206., "Save on this Mac")
                    };
                    let fallback = review
                        .as_ref()
                        .and_then(|s| s.original.as_ref().ok())
                        .filter(|(name, previous, _)| {
                            name != &previous
                                .board
                                .split_whitespace()
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .map_or(board.as_str(), |(name, _, _)| name.as_str());
                    title_input(ui, at(top, 36.), &mut self.name, fallback);
                    let value = if self.name.trim().is_empty() {
                        fallback
                    } else {
                        self.name.trim()
                    };
                    if !store::valid_name(value) {
                        message(
                            ui,
                            at(top + 43., 48.),
                            "Use up to 64 characters on one line.",
                            GOLD,
                        );
                    } else {
                        if review.is_some() {
                            message(
                                ui,
                                at(322., 53.),
                                format!(
                                    "Save {text}\nThis replaces the study above. Its earlier progress will be lost."
                                ),
                                GOLD,
                            );
                        } else {
                            message(
                                ui,
                                note,
                                if view::at_limit(setup, p.iterations) || p.exploitability_pct <= 0.
                                {
                                    "You can reopen and inspect this strategy. More training would require a new solve."
                                } else {
                                    "This keeps the learned strategy and remaining time on this Mac. Later rounds are saved only when you choose Save progress again."
                                },
                                MUTED,
                            );
                        }
                        if button(
                            ui,
                            action,
                            name,
                            Some(if review.is_some() { GOLD } else { MINT }),
                        ) {
                            return Some(Choice::Save(value.to_owned()));
                        }
                    }
                } else if !self.saving {
                    let inspect_only = review.as_deref().is_some_and(Review::inspect_only);
                    message(
                        ui,
                        note,
                        if inspect_only {
                            "Inspect only. Training has ended. Replace Study discards unsaved edits and closes the current result. Loading uses some of the remaining time."
                        } else {
                            "Replace Study closes the current result and discards unsaved edits before loading. The file stays here. Loading uses part of the remaining time."
                        },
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
