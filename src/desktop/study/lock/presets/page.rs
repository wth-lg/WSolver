use super::*;
use file::Slot;

enum Entry {
    Empty,
    Unavailable(String),
    Saved(Vec<u8>, Result<Vec<Rule>, String>),
}

impl Entry {
    fn read(slot: Slot, study: &Study) -> Self {
        match slot.read() {
            Ok(None) => Self::Empty,
            Err(e) => Self::Unavailable(e),
            Ok(Some(bytes)) => {
                let rules = file::decode(&bytes).and_then(|set| set.resolve(study));
                Self::Saved(bytes, rules)
            }
        }
    }

    fn describe(&self, ui: &mut Ui, name: &str, study: &Study, scale: f32) {
        ui.set_width(ui.available_width() - 10.);
        let caption = match self {
            Self::Empty => "Empty",
            Self::Saved(_, Ok(rules)) if rules.len() == 1 => "1 pinned rule",
            Self::Saved(_, Ok(_)) => "2 pinned rules",
            _ => "Unavailable",
        };
        ui.label(
            RichText::new(format!("Set {name}   ·   {caption}"))
                .font(bold(19. * scale))
                .color(TEXT),
        );
        ui.add_space(10.);
        match self {
            Self::Unavailable(e) | Self::Saved(_, Err(e)) => {
                ui.colored_label(GOLD, e);
            }
            Self::Empty => {
                ui.colored_label(
                    MUTED,
                    "Save up to two rules for one seat at different decisions.",
                );
            }
            Self::Saved(_, Ok(rules)) => {
                for (n, rule) in rules.iter().enumerate() {
                    ui.push_id(n, |ui| rule.show(ui, n + 1, study, None));
                    ui.add_space(10.);
                }
            }
        }
    }
}

pub(in crate::desktop::study::lock) struct Page {
    slots: [Entry; 2],
    save: Option<Result<Recipe, String>>,
    delete: Option<usize>,
    notice: Option<Result<String, String>>,
    focus: bool,
}

impl Page {
    pub fn new(study: &Study, pins: &[Rule]) -> Self {
        Self {
            slots: [Slot::A, Slot::B].map(|slot| Entry::read(slot, study)),
            save: (!pins.is_empty()).then(|| Recipe::capture(study, pins)),
            delete: None,
            notice: None,
            focus: true,
        }
    }

    pub fn back(&self) -> &'static str {
        if self.delete.is_some() {
            "Cancel"
        } else {
            "Back to pins"
        }
    }

    pub fn cancel_delete(&mut self) -> bool {
        let cancelled = self.delete.take().is_some();
        self.focus = cancelled;
        cancelled
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        scale: f32,
    ) -> Option<(&'static str, Vec<Rule>)> {
        if self.focus && !ui.is_sizing_pass() {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(self.back())));
            self.focus = false;
        }
        let title = "River rules on this Mac";
        heading(ui, r.min + vec2(0., 20.), title, 23. * scale, TEXT);
        let board = board_text(&study.board);
        let spot = study.solved.tree().spot();
        let context = format!(
            "{board}   ·   Pot {} bb   ·   {} bb behind",
            spot.pot, spot.stack
        );
        label(ui, r.min + vec2(0., 63.), &context, 16. * scale, TEXT);
        readout(ui, r.with_max_y(r.top() + 74.), "saved river", || {
            format!("{title}. {context}")
        });
        note(
            ui,
            rect(r.left(), r.top() + 88., r.width(), 60.),
            "Each set stores your pins, live hand shares, board, pot, stacks, sizes and both ranges. Reopen on the same unlocked river and solve again. Drafts and strategies stay out of the file.",
            15. * scale,
            MUTED,
        );
        let w = (r.width() - 20.) / 2.;
        for (i, (slot, name)) in [(Slot::A, "A"), (Slot::B, "B")].into_iter().enumerate() {
            let panel = rect(
                r.left() + i as f32 * (w + 20.),
                r.top() + 156.,
                w,
                r.height() - 242.,
            );
            ui.painter().rect_filled(panel, 12, WELL);
            let area = panel.shrink(18.);
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(("slot", i))
                    .max_rect(area.with_max_y(area.bottom() - 56.)),
            );
            child.style_mut().override_font_id = Some(FontId::proportional(15. * scale));
            let entry = &mut self.slots[i];
            ScrollArea::vertical().show(&mut child, |ui| entry.describe(ui, name, study, scale));
            let left = rect(area.left(), area.bottom() - 40., 184., 40.);
            let right = rect(area.right() - 152., left.top(), 152., 40.);
            let outcome = match entry {
                Entry::Saved(bytes, _)
                    if self.delete == Some(i)
                        && control(ui, left, &format!("Delete {name} now"), Some(CORAL), scale) =>
                {
                    self.delete = None;
                    slot.remove(bytes)
                        .map(|()| format!("Set {name} removed. Your pins are unchanged."))
                }
                _ if self.delete.is_some() => continue,
                Entry::Empty => {
                    let Some(Ok(set)) = &self.save else { continue };
                    if !control(ui, left, &format!("Save {name}"), Some(MINT), scale) {
                        continue;
                    }
                    slot.save(set).map(|()| {
                        format!("Saved set {name} on this Mac. Back to pins keeps your rules.")
                    })
                }
                Entry::Saved(bytes, rules) => {
                    if self.save.is_none()
                        && let Ok(pins) = rules
                        && control(ui, left, &format!("Open {name}"), Some(MINT), scale)
                    {
                        // This Study and its pins were immutable while the page was open.
                        // Reject a changed file before moving the reviewed set into place.
                        match slot.check(bytes) {
                            Ok(()) => return Some((name, std::mem::take(pins))),
                            Err(e) => self.notice = Some(Err(e)),
                        }
                    }
                    if control(ui, right, &format!("Delete {name}…"), None, scale) {
                        self.delete = Some(i);
                        self.focus = true;
                        ui.ctx().request_discard("Confirm deletion");
                        break;
                    }
                    continue;
                }
                Entry::Unavailable(_) => continue,
            };
            self.notice = Some(outcome);
            *entry = Entry::read(slot, study);
            self.focus = true;
            ui.ctx().request_discard("Update saved rules");
        }
        let (message, color) = if self.delete.is_some() {
            (
                "Remove this set from this Mac? Choose Cancel or press Esc to keep it. Your current pins stay unchanged.",
                GOLD,
            )
        } else if let Some(status) = &self.notice {
            match status {
                Ok(msg) => (msg.as_str(), MINT),
                Err(msg) => (msg.as_str(), CORAL),
            }
        } else {
            match &self.save {
                Some(Err(e)) => (e.as_str(), GOLD),
                Some(Ok(_)) => (
                    "Save your current pins in an empty slot. To open a different set, clear the pins first.",
                    TEXT,
                ),
                None if !self
                    .slots
                    .iter()
                    .any(|s| matches!(s, Entry::Saved(_, Ok(_)))) =>
                {
                    (
                        "No matching sets. Pin a rule in Draft or return to the original setup.",
                        MUTED,
                    )
                }
                None => (
                    "Open a set to review the pins. This keeps your draft and starts no solve.",
                    TEXT,
                ),
            }
        };
        note(
            ui,
            rect(r.left(), r.bottom() - 64., r.width(), 64.),
            message,
            16. * scale,
            color,
        );
        None
    }
}
