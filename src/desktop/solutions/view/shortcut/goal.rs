//! A goal belongs to the reviewed pin. Editing never starts or grades a drill.
use super::*;
use crate::history::Date;

pub(super) struct Editor {
    name: String,
    date: String,
    focus: bool,
    error: Option<String>,
}

pub(super) enum Action {
    Cancel,
    Save(Option<Goal>),
    Reload,
}

pub(super) fn due(date: Option<Date>) -> (String, Color32) {
    let Some(date) = date else {
        return ("No review date".into(), MUTED);
    };
    match local_day(false) {
        Some(today) if date < today => (format!("Overdue · {date}"), GOLD),
        Some(today) if date == today => (format!("Due today · {date}"), GOLD),
        _ => (format!("Review · {date}"), MINT),
    }
}

// Use the Mac calendar even when the next local day is shorter or longer than 24 hours.
#[cfg(target_os = "macos")]
fn local_day(tomorrow: bool) -> Option<Date> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs()
        .try_into()
        .ok()?;
    let mut local = std::mem::MaybeUninit::uninit();
    // SAFETY: localtime_r initializes our tm on success. mktime normalizes
    // that same private value with daylight saving determined for the new day.
    let day = unsafe {
        if libc::localtime_r(&now, local.as_mut_ptr()).is_null() {
            return None;
        }
        let mut day = local.assume_init();
        if tomorrow {
            day.tm_mday += 1;
            day.tm_hour = 12;
            day.tm_isdst = -1;
            if libc::mktime(&mut day) == -1 {
                return None;
            }
        }
        day
    };
    Date::parse(&format!(
        "{:04}-{:02}-{:02}",
        day.tm_year + 1900,
        day.tm_mon + 1,
        day.tm_mday
    ))
}

#[cfg(not(target_os = "macos"))]
fn local_day(_: bool) -> Option<Date> {
    None
}

impl Editor {
    pub fn new(goal: Option<&Goal>) -> Self {
        Self {
            name: goal.map(|g| g.name.clone()).unwrap_or_default(),
            date: goal
                .and_then(|g| g.date)
                .map(|d| d.to_string())
                .unwrap_or_default(),
            focus: true,
            error: None,
        }
    }

    pub fn failed(&mut self, message: String) {
        self.error = Some(message);
        self.focus = true;
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        source: &str,
        existing: bool,
        busy: bool,
    ) -> Option<Action> {
        let modal = Modal::new(Id::unique("practice goal"))
            .frame(Frame::new().inner_margin(24).corner_radius(16).fill(PANEL))
            .show(ctx, |ui| self.contents(ui, source, existing, busy));
        if !busy && modal.should_close() {
            Some(if self.error.is_some() {
                Action::Reload
            } else {
                Action::Cancel
            })
        } else {
            modal.inner
        }
    }

    fn contents(
        &mut self,
        ui: &mut Ui,
        source: &str,
        existing: bool,
        busy: bool,
    ) -> Option<Action> {
        ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
            node.set_modal();
            node.set_label("Practice goal");
        });
        ui.set_width(500.);
        ui.spacing_mut().item_spacing.y = 10.;
        ui.label(RichText::new("Practice goal").font(bold(23.)).color(TEXT));
        ui.add(Label::new(RichText::new(source).font(bold(16.)).color(MINT)).truncate());
        ui.label("Save a goal and optional date with this pin on your Mac. Unpinning or replacing it clears the goal. You can practice anytime.");
        if busy {
            ui.label("Updating goal…");
            return None;
        }
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).color(CORAL));
            let (_, row) = ui.allocate_space(vec2(146., 38.));
            if std::mem::take(&mut self.focus) {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Reload pin")));
            }
            return (button(ui, row, "Reload pin", Some(MINT)) && !repeating(ui))
                .then_some(Action::Reload);
        }
        let first = std::mem::take(&mut self.focus);
        for (label, field, hint, limit) in [
            ("Goal", &mut self.name, "River calls facing a bet", 65),
            (
                "Review date · optional · YYYY-MM-DD",
                &mut self.date,
                "No date",
                11,
            ),
        ] {
            let title = ui.label(RichText::new(label).color(TEXT));
            let id = ui.make_persistent_id(label);
            if first {
                TextEdit::store_state(ui.ctx(), id, Default::default());
            }
            let edit = ui
                .add(
                    TextEdit::singleline(field)
                        .id(id)
                        .hint_text(hint)
                        .char_limit(limit)
                        .desired_width(f32::INFINITY)
                        .margin(8),
                )
                .labelled_by(title.id);
            if first && label == "Goal" {
                edit.request_focus();
            }
        }
        let (_, dates) = ui.allocate_space(vec2(500., 32.));
        let cell = |i: f32| rect(dates.left() + i * 118., dates.top(), 108., 32.);
        for (i, title) in ["Today", "Tomorrow"].into_iter().enumerate() {
            if let Some(day) = local_day(i == 1)
                && button(ui, cell(i as f32), title, None)
                && !repeating(ui)
            {
                self.date = day.to_string();
            }
        }
        if button(ui, cell(2.), "Clear date", None) && !repeating(ui) {
            self.date.clear();
        }
        let goal = Goal::new(&self.name, &self.date);
        let (msg, color) = if let Err(message) = goal.as_ref() {
            (*message, if self.name.is_empty() { MUTED } else { CORAL })
        } else {
            (
                "Dates use local time. Finishing a drill won’t change your review date.",
                MUTED,
            )
        };
        ui.label(RichText::new(msg).color(color));
        let (_, row) = ui.allocate_space(vec2(500., 40.));
        if button(ui, row.with_max_x(row.left() + 92.), "Cancel", None) {
            return Some(Action::Cancel);
        }
        if existing
            && button(
                ui,
                rect(row.left() + 104., row.top(), 124., 40.),
                "Forget goal",
                None,
            )
            && !repeating(ui)
        {
            return Some(Action::Save(None));
        }
        let save = row.with_min_x(row.right() - 166.);
        if let Ok(goal) = goal
            && button(ui, save, "Save goal on Mac", Some(MINT))
            && !repeating(ui)
        {
            return Some(Action::Save(Some(goal)));
        }
        None
    }
}
