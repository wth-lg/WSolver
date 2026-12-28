//! A private copy of the form leaves the solver and its last report untouched.
mod data;
mod hand;
mod setup;
mod view;
mod workers;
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
    single: bool,
}

pub(super) struct Turn {
    draft: Draft,
    settings: Settings,
    job: Option<Worker<Reply>>,
    progress: Arc<AtomicU32>,
    preview: workers::Preview,
    training: Option<usize>,
    previous: Option<(Draft, Settings, Run)>,
    run: Option<Run>,
    error: Option<String>,
    escaping: bool,
    restore_detail_focus: bool,
    stage: Option<u64>,
}

enum Reply {
    Run(Run),
    Prices(wsolver::three::Prices),
}

enum Nav {
    Hand(Option<usize>),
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
                single: false,
            },
            job: None,
            progress: Arc::default(),
            preview: workers::Preview::default(),
            training: None,
            previous: None,
            run: None,
            error: None,
            escaping: false,
            restore_detail_focus: false,
            stage: None,
        }
    }

    fn launch(
        &mut self,
        task: impl FnOnce(&std::sync::atomic::AtomicBool) -> Result<Reply, String> + Send + 'static,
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
                    Ok(Reply::Run(run)) => self.run = Some(run),
                    Ok(Reply::Prices(prices)) => self.run.as_mut().unwrap().save_prices(prices),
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
            } else if self.run.is_some() {
                "Pricing this hand…".into()
            } else if let Some(n) = self.training {
                let count = workers::count(n);
                if done == self.settings.rounds {
                    format!("Measuring seat gains…   ·   {count}")
                } else {
                    format!(
                        "Training   ·   {done} of {} rounds   ·   {count}",
                        self.settings.rounds
                    )
                }
            } else {
                "Reading this line…".to_owned()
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
                self.error = Some(
                    if self.run.is_some() {
                        "Pricing stopped. Choose a hand to try again."
                    } else {
                        "Stopped. Your inputs are still here."
                    }
                    .into(),
                );
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(24));
            return false;
        }
        if let Some(run) = &mut self.run {
            let restore = std::mem::take(&mut self.restore_detail_focus);
            if restore {
                focus(ui, "Hand detail");
            }
            if let Some(nav) = view::browse(
                ui,
                body,
                gap,
                run,
                escape,
                first && !restore,
                self.error.as_deref(),
            ) {
                self.error = None;
                match nav {
                    Nav::Hand(selected) => {
                        self.restore_detail_focus = selected.is_none();
                        run.selected = selected;
                        if let Some(i) = selected
                            && run.page().hands[i].prices.is_none()
                        {
                            // The job slot freezes navigation. Cancellation leaves the profile here for retry.
                            let cards = run.page().hands[i].cards;
                            let trained = run.trained.clone();
                            let line = run.line.clone();
                            self.launch(move |stop| {
                                trained.profile.price_quote(&line, stop)?;
                                let prices = trained
                                    .profile
                                    .price(&line, cards, stop)?
                                    .ok_or("No deals reach this hand. Choose another hand.")?;
                                Ok(Reply::Prices(prices))
                            });
                        }
                    }
                    Nav::Edit => {
                        self.previous =
                            Some((self.draft.clone(), self.settings, self.run.take().unwrap()));
                    }
                    Nav::Back(len) => run.back(len),
                    Nav::Follow(step) => {
                        let run = self.run.take().unwrap();
                        self.training = None;
                        self.launch(move |stop| run.follow(step, stop).map(Reply::Run));
                    }
                }
                self.stage = None;
                ui.ctx().request_discard("Follow trained line");
            }
            return false;
        }
        self.edit(ui, form, body.with_min_x(form.right() + gap), escape, first)
    }
}
fn focus(ui: &Ui, key: impl AsIdSalt) {
    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(key)));
}
