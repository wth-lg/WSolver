mod play;
mod prizes;
mod sampled;
mod setup;
mod streets;

use crate::desktop::paint::*;
use eframe::egui::*;
use play::Study;
use prizes::Payouts;
use setup::Draft;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

struct Job<T> {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<Result<T, String>>,
}

#[derive(Default)]
pub(super) struct Table {
    draft: Draft,
    payouts: Payouts,
    screen: Screen<Study>,
    wide: sampled::Wide,
    explorer: streets::Panel,
    flops: Option<Box<streets::Panel>>,
    mode: Mode,
    editing: bool,
}

#[derive(Default, PartialEq)]
enum Mode {
    #[default]
    Preflop,
    Wide,
    Streets,
    Flops,
}

#[derive(Default)]
enum Screen<T> {
    #[default]
    First,
    Running(Job<T>),
    Ready(Box<T>),
    Edited,
    Error(String),
}

impl Drop for Table {
    fn drop(&mut self) {
        self.screen.stop();
        self.explorer.stop();
        if let Some(panel) = &self.flops {
            panel.stop();
        }
    }
}

impl Table {
    pub(super) fn caption(&self) -> &'static str {
        if matches!(self.mode, Mode::Streets | Mode::Flops) {
            "Selected boards   ·   No rake"
        } else {
            "Restricted preflop   ·   No rake"
        }
    }

    fn start(&mut self, reprice: bool) {
        let prizes = self.payouts.enabled.then_some(&self.payouts.text);
        if self.draft.too_long() || prizes.is_some_and(|p| p.len() > 512) {
            self.editing = true;
            self.screen =
                Screen::Error("Use up to 16 KiB per range and 512 bytes per setting.".into());
            return;
        }
        let prizes = prizes.cloned();
        let resume = match &self.screen {
            Screen::Ready(study) if reprice => Some(study.position()),
            _ => None,
        };
        let draft = self.draft.clone();
        self.screen = Screen::launch(move |flag| {
            let mut study = draft.solve(prizes.as_deref(), flag)?;
            if let Some(position) = resume {
                study.resume(position)?;
            }
            Ok(study)
        });
        self.editing = false;
    }
}

impl<T: Send + 'static> Screen<T> {
    fn launch(task: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        match thread::Builder::new()
            .name("preflop table".into())
            .spawn(move || task(&flag))
        {
            Ok(handle) => Screen::Running(Job { cancel, handle }),
            Err(_) => Screen::Error("Could not start the table worker. Try again.".into()),
        }
    }

    fn running(&mut self, ui: &Ui, row: Rect, area: Rect, title: &str, detail: &str) -> bool {
        if matches!(self, Screen::Running(job) if job.handle.is_finished()) {
            let Screen::Running(job) = std::mem::take(self) else {
                unreachable!()
            };
            let result = job.handle.join();
            *self = if job.cancel.load(Ordering::Relaxed) {
                Screen::Error("Stopped. Edit your setup or run it again.".into())
            } else {
                match result {
                    Ok(Ok(study)) => Screen::Ready(Box::new(study)),
                    Ok(Err(error)) if error.len() > 160 => Screen::Error(
                        "Check the hands and weights. Use two distinct cards per hand.".into(),
                    ),
                    Ok(Err(error)) => Screen::Error(error),
                    Err(_) => Screen::Error("Table study stopped unexpectedly.".into()),
                }
            };
        }
        let end = row.with_min_x(row.right() - 124.);
        if let Screen::Running(job) = self {
            heading(ui, row.left_center(), title, 17., TEXT);
            if job.cancel.load(Ordering::Relaxed) {
                label(ui, end.left_center(), "Stopping…", 15., GOLD);
            } else if button(ui, end, "Cancel", Some(GOLD)) {
                job.cancel.store(true, Ordering::Relaxed);
            }
            panel(ui, area);
            heading(ui, area.min + vec2(22., 32.), detail, 19., TEXT);
            label(
                ui,
                area.min + vec2(22., 65.),
                "You can switch tools while this runs.",
                15.,
                MUTED,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(32));
            return true;
        }

        false
    }

    fn stop(&self) {
        if let Self::Running(job) = self {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl Table {
    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("preflop table").max_rect(body));
        let row = body.with_max_y(body.top() + 34.);
        let area = body.with_min_y(row.bottom() + gap);
        let end = row.with_min_x(row.right() - 124.);

        if matches!(self.mode, Mode::Streets | Mode::Flops) {
            let panel = if self.mode == Mode::Flops {
                self.flops
                    .get_or_insert_with(|| Box::new(streets::Panel::flops()))
                    .as_mut()
            } else {
                &mut self.explorer
            };
            if panel.streets(ui, row, area, gap) {
                self.mode = Mode::Preflop;
                ui.ctx().request_discard("Return to preflop");
            }
            return;
        }
        if self.mode == Mode::Wide {
            if self.wide.show(ui, row, area, gap) {
                self.mode = Mode::Preflop;
                ui.ctx().request_discard("Return to exact table");
            }
            return;
        }
        if matches!(self.screen, Screen::First) {
            self.start(false);
        }
        if self.screen.running(
            ui,
            row,
            area,
            "Building exact study…",
            "Checking deals and training the table",
        ) {
            return;
        }
        self.editing |= matches!(self.screen, Screen::Error(_));
        let wide = rect(row.left() + 525., row.top(), 108., 34.);
        if button(ui, wide, "Wide ranges", None) {
            self.mode = Mode::Wide;
            ui.ctx().request_discard("Open sampled table");
            return;
        }
        let streets = rect(wide.right() + 6., row.top(), 98., 34.);
        if button(ui, streets, "All streets", Some(GOLD)) {
            self.mode = Mode::Streets;
            ui.ctx().request_discard("Open all streets");
            return;
        }
        if button(
            ui,
            rect(streets.right() + 6., row.top(), 114., 34.),
            "Several flops",
            None,
        ) {
            self.mode = Mode::Flops;
            ui.ctx().request_discard("Open several flops");
            return;
        }
        for (i, title) in ["Shove or fold", "Unequal stacks", "Bubble"]
            .into_iter()
            .enumerate()
        {
            let tile = rect(
                row.left() + i as f32 * 124.,
                row.top(),
                if i == 2 { 74. } else { 118. },
                34.,
            );
            if button(
                ui,
                tile,
                title,
                (self.draft.preset == Some(i)).then_some(BLUE),
            ) {
                self.draft = Draft::preset(i);
                self.payouts = Payouts {
                    enabled: i == 2,
                    ..Default::default()
                };
                self.start(false);
                ui.ctx().request_discard("Load table study");
                return;
            }
        }
        for (prizes, title, offset, width) in [
            (false, "Chips", 332., 68.),
            (true, "Prizes · ICM", 406., 108.),
        ] {
            let selected = self.payouts.enabled == prizes;
            let tile = rect(row.left() + offset, row.top(), width, 34.);
            if button(ui, tile, title, selected.then_some(MINT)) && !selected {
                self.payouts.enabled = prizes;
                if self.editing {
                    self.screen = Screen::Edited;
                } else {
                    self.start(true);
                }
                ui.ctx().request_discard("Change table objective");
                return;
            }
        }
        if self.editing {
            if matches!(self.screen, Screen::Ready(_)) && button(ui, end, "Back to study", None) {
                self.editing = false;
                ui.ctx().request_discard("Resume study");
                return;
            }
            let error = if let Screen::Error(error) = &self.screen {
                Some(error.as_str())
            } else {
                None
            };
            let training = setup::Training::Exact(&mut self.payouts);
            let (changed, run) = self.draft.edit(ui, area, gap, error, training);
            if changed {
                self.draft.preset = None;
                self.screen = Screen::Edited;
                ui.ctx().request_discard("Discard old table strategy");
            }
            if run {
                self.start(false);
                ui.ctx().request_discard("Train preflop table");
            }
        } else if let Screen::Ready(study) = &mut self.screen {
            if button(ui, end, "Edit setup", Some(MINT)) {
                self.editing = true;
                ui.ctx().request_discard("Edit table");
            }
            study.show(ui, area, gap, self.draft.preset);
        }
    }
}
