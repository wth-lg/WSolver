//! A private copy of the form leaves the solver and its last report untouched.
mod data;
mod view;
use super::{Draft, lesson::repeating, worker::Worker};
use crate::desktop::paint::*;
use data::Run;
use eframe::egui::*;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

pub(super) const TITLE: &str = "Train turn";

#[derive(Clone, Copy)]
struct Settings {
    rounds: u32,
    plus: bool,
}

pub(super) struct Turn {
    draft: Draft,
    settings: Settings,
    job: Option<Worker<Run>>,
    progress: Arc<AtomicU32>,
    reading: bool,
    run: Option<Run>,
    error: Option<String>,
    escaping: bool,
    stage: Option<u64>,
}

enum Nav {
    Back(usize),
    Edit,
    Follow(wsolver::three::Step),
}

impl Turn {
    pub fn new(draft: Draft) -> Self {
        Self {
            draft,
            settings: Settings {
                rounds: 32,
                plus: false,
            },
            job: None,
            progress: Arc::default(),
            reading: false,
            run: None,
            error: None,
            escaping: false,
            stage: None,
        }
    }

    fn launch(
        &mut self,
        task: impl FnOnce(&std::sync::atomic::AtomicBool) -> Result<Run, String> + Send + 'static,
    ) {
        self.error = None;
        match Worker::start(task) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, form: Rect, gap: f32) -> bool {
        if self.job.is_some() {
            if let Some(result) = Worker::poll(&mut self.job) {
                match result {
                    Ok(run) => self.run = Some(run),
                    Err(e) => self.error = Some(e),
                }
            }
            if self.job.is_none() {
                self.stage = None;
            }
        }
        let first = self.stage.is_none();
        let stage = *self
            .stage
            .get_or_insert_with(|| ui.ctx().cumulative_pass_nr());
        let ui = &mut ui.new_child(UiBuilder::new().id_salt(("turn", stage)).max_rect(body));
        let enabled = ui.is_enabled()
            && !Popup::is_any_open(ui.ctx())
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !ui.ctx().text_edit_focused();
        self.escaping |= enabled
            && !repeating(ui)
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let escape = enabled && self.escaping && ui.input(|i| i.key_released(Key::Escape));
        self.escaping &= enabled && ui.input(|i| i.key_down(Key::Escape));
        if let Some(job) = &self.job {
            let done = self.progress.load(Ordering::Relaxed);
            let text = if self.error.is_some() {
                "Stopping…".into()
            } else if self.reading {
                "Reading this line…".to_owned()
            } else if done == self.settings.rounds {
                "Measuring seat gains…".into()
            } else {
                format!(
                    "Training   ·   {done} of {} rounds   ·   1 worker",
                    self.settings.rounds
                )
            };
            panel(ui, body);
            let at = body.center() - vec2(0., 25.);
            ui.painter()
                .text(at, Align2::CENTER_CENTER, &text, bold(20.), TEXT);
            readout(ui, body, "progress", || text.clone());
            if first {
                focus(ui, "Cancel");
            }
            if escape
                || (button(
                    ui,
                    Rect::from_center_size(at + vec2(0., 60.), vec2(145., 38.)),
                    "Cancel",
                    Some(GOLD),
                ) && !repeating(ui))
            {
                job.cancel();
                self.stage = None;
                self.error = Some("Stopped. Your inputs are still here.".into());
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(24));
            return false;
        }
        if let Some(run) = &self.run {
            if let Some(nav) = view::browse(ui, body, gap, run, escape, first) {
                match nav {
                    Nav::Edit => self.run = None,
                    Nav::Back(len) => self.run.as_mut().unwrap().back(len),
                    Nav::Follow(step) => {
                        let run = self.run.take().unwrap();
                        self.reading = true;
                        self.launch(move |stop| run.follow(step, stop));
                    }
                }
                self.stage = None;
                ui.ctx().request_discard("Follow trained line");
            }
            return false;
        }
        panel(ui, form);
        let r = form.shrink(14.);
        if first {
            focus(ui, "Back to solver");
        }
        if escape
            || (button(
                ui,
                r.with_max_y(r.top() + 29.).with_max_x(r.left() + 137.),
                "Back to solver",
                None,
            ) && !repeating(ui))
        {
            return true;
        }
        match self.draft.edit(ui, r, true) {
            Err(e) => self.error = Some(e),
            Ok(true) => self.error = None,
            _ => {}
        }
        let desk = body.with_min_x(form.right() + gap);
        if view::setup(ui, desk, &self.draft, self.error.as_deref()) {
            self.draft = Draft {
                board: "Qs 8s 4d 2c".into(),
                pot: "10".into(),
                stacks: ["11", "2", "11"].map(String::from),
                ranges: ["KsJs,KhKd:0.25", "8c8d,JsTs,AsTs", "AcAd"].map(String::from),
                turn: "50".into(),
                river: "100".into(),
                ..Draft::default()
            };
            self.error = None;
            focus(ui, "Start training");
            ui.ctx().request_discard("Load short call");
            return false;
        }
        let y = r.bottom() - 159.;
        let controls = |i: usize, n: usize, row: f32, name: &str, selected: bool| {
            let w = (r.width() + 6.) / n as f32;
            let b = button_response(
                ui,
                rect(r.left() + i as f32 * w, y + row, w - 6., 32.),
                name,
                selected.then_some(BLUE),
            );
            b.widget_info(|| WidgetInfo::selected(Role::RadioButton, b.enabled(), selected, name));
            b.clicked() && !repeating(ui)
        };
        let mut changed = false;
        for (i, (n, name)) in [(1, "1 round"), (32, "32 rounds"), (128, "128 rounds")]
            .into_iter()
            .enumerate()
        {
            if controls(i, 3, 0., name, self.settings.rounds == n) {
                self.settings.rounds = n;
                changed = true;
            }
        }
        for (i, name) in ["Stock", "DCFR+"].into_iter().enumerate() {
            if controls(i, 2, 40., name, self.settings.plus == (i == 1)) {
                self.settings.plus = i == 1;
                changed = true;
            }
        }
        if changed {
            self.error = None;
            ui.ctx().request_discard("Select training settings");
        }
        label(
            ui,
            pos2(r.left(), y + 95.),
            "1 worker    ·    Fixed rounds    ·    128 MiB",
            13.,
            MUTED,
        );
        if button(
            ui,
            r.with_min_y(r.bottom() - 42.),
            "Start training",
            Some(MINT),
        ) && !repeating(ui)
        {
            let draft = self.draft.clone();
            let settings = self.settings;
            self.progress.store(0, Ordering::Relaxed);
            let progress = self.progress.clone();
            self.reading = false;
            self.launch(move |stop| Run::train(draft, settings, stop, &progress));
            self.stage = None;
            ui.ctx().request_discard("Train turn");
        }
        false
    }
}
fn focus(ui: &Ui, key: impl AsIdSalt) {
    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(key)));
}
