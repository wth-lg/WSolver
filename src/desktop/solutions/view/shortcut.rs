//! Home keeps only a preview. A click must still match both the pin and its file.
use super::*;

enum Loaded {
    Preview(Pin, Option<Box<Entry>>),
    Drill(Box<SavedDrill>),
}

#[derive(Default)]
pub(in crate::desktop) struct Shortcut {
    job: Option<Job<Loaded>>,
    pin: Pin,
    entry: Option<Box<Entry>>,
    error: Option<String>,
}

impl Shortcut {
    pub fn new(ctx: &Context, paused: bool) -> Self {
        Self {
            job: Some(Job::start(ctx, move || {
                let pin = Pin::load();
                let entry = if paused {
                    None
                } else {
                    pin.preview().ok().map(Box::new)
                };
                Ok(Loaded::Preview(pin, entry))
            })),
            ..Self::default()
        }
    }

    pub fn pin_status(&self, saved: &SavedDrill) -> String {
        if self.job.is_some() {
            return "Checking pin…".into();
        }
        match self.pin {
            Pin::Saved(slot, revision, _)
                if slot == saved.slot && Some(revision) == saved.revision =>
            {
                "Same pin".into()
            }
            Pin::Saved(slot, _, _) if slot == saved.slot => "Pin changed".into(),
            Pin::Saved(slot, _, _) => format!("Pin on {slot:02}"),
            Pin::Empty => "Not pinned".into(),
            Pin::Damaged => "Pin unavailable".into(),
        }
    }

    pub fn visible(&self) -> bool {
        self.pin != Pin::Empty
    }

    pub fn available(&self) -> bool {
        self.error.is_none() && self.entry.as_ref().is_some_and(|e| e.preview.is_some())
    }

    pub fn poll(&mut self, ui: &mut Ui) -> Option<View> {
        let Some(result) = self.job.as_ref()?.poll(ui.ctx()) else {
            if self.visible() {
                ui.disable();
            }
            return None;
        };
        self.job = None;
        match result {
            Ok(Loaded::Drill(drill)) => {
                // A key sent while Home was loading must not answer the first question.
                ui.input_mut(|i| i.events.retain(|event| !matches!(event, Event::Key { .. })));
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to solutions")));
                return Some(View {
                    drill: Some(drill),
                    ..View::default()
                });
            }
            Ok(Loaded::Preview(pin, entry)) => {
                if self.visible() && pin == Pin::Empty {
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Browse drills")));
                }
                self.pin = pin;
                self.entry = entry;
                self.error = None;
            }
            Err(message) => {
                self.error = Some(message);
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Choose saved decision")));
            }
        }
        None
    }

    // Return true to choose another decision on the shelf.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        busy: bool,
        limits: &mut limits::Panel,
    ) -> bool {
        panel(ui, area);
        let r = area.shrink2(vec2(18., (area.height() * 0.09).min(20.)));
        let p = r.left_top();
        let preview = self
            .entry
            .as_ref()
            .and_then(|e| e.preview.as_ref())
            .filter(|_| self.error.is_none());
        let title = match preview {
            Some(s) => format!("Pinned on this Mac   ·   {}", solver(s.method)),
            None => "Pinned solution unavailable".into(),
        };
        let color = if preview.is_some() { MINT } else { GOLD };
        heading(ui, p + vec2(0., 8.), &title, 14., color);
        readout(ui, r.with_max_y(p.y + 18.), "pin status", || title.clone());
        let actions = r.with_min_y(r.bottom() - (area.height() * 0.24).min(44.));
        let body = r.with_min_y(p.y + 21.).with_max_y(actions.top() - 4.);
        if let Some(error) = &self.error {
            paragraph(ui, body, error, CORAL);
        } else if let Some(s) = preview {
            let row = body.height() / 3.;
            row_label(
                ui,
                body.with_max_y(body.top() + row),
                RichText::new(&s.name).font(bold(19.)).color(TEXT),
            );
            let board = s
                .cards
                .iter()
                .copied()
                .map(chop_solver::cards::card_name)
                .collect::<Vec<_>>()
                .join(" ");
            label(ui, pos2(p.x, body.center().y), &board, 14., TEXT);
            readout(
                ui,
                body.with_min_y(body.top() + row)
                    .with_max_y(body.bottom() - row),
                "saved board",
                || card_names(&s.cards),
            );
            row_label(
                ui,
                body.with_min_y(body.bottom() - row),
                RichText::new(&s.decision).size(14.).color(MUTED),
            );
        } else {
            paragraph(
                ui,
                body,
                "The save changed or can’t be read. Choose another decision or unpin it.",
                MUTED,
            );
        }
        let open = actions.with_max_x(r.right() - 98.);
        if preview.is_none() {
            if button(ui, open, "Choose saved decision", None) && !repeating(ui) {
                return true;
            }
        } else if busy || self.job.is_some() {
            label(
                ui,
                open.left_center(),
                if busy {
                    "Waiting for Study…"
                } else {
                    "Checking pin…"
                },
                14.,
                MUTED,
            );
        } else if button(ui, open, "Practice 5 questions", Some(MINT))
            && !repeating(ui)
            && let Some(entry) = self.entry.clone()
        {
            let pin = self.pin.clone();
            let prior = limits.take_job();
            self.job = Some(Job::start(ui.ctx(), move || {
                if let Some(job) = prior {
                    let _ = job.recv();
                }
                let drill = SavedDrill::load(*entry)?;
                if Pin::load() != pin {
                    return Err("The pin changed. Choose a saved decision again.".into());
                }
                Ok(Loaded::Drill(drill))
            }));
        }
        if button(ui, actions.with_min_x(r.right() - 88.), "Unpin", None)
            && !repeating(ui)
            && self.job.is_none()
        {
            let pin = self.pin.clone();
            self.job = Some(Job::start(ui.ctx(), move || {
                Ok(Loaded::Preview(pin.change(None)?, None))
            }));
        }
        false
    }
}
