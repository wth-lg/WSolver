mod play;
mod setup;

use crate::desktop::paint::*;
use eframe::egui::*;
use play::Study;
use setup::Draft;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

struct Job {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<Result<Study, String>>,
}

#[derive(Default)]
pub(super) struct Table {
    draft: Draft,
    screen: Screen,
    editing: bool,
}

#[derive(Default)]
enum Screen {
    #[default]
    First,
    Running(Job),
    Ready(Box<Study>),
    Edited,
    Error(String),
}

impl Drop for Table {
    fn drop(&mut self) {
        if let Screen::Running(job) = &self.screen {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl Table {
    fn start(&mut self) {
        if self.draft.too_long() {
            self.screen =
                Screen::Error("Use up to 16 KiB per range and 512 bytes per setting.".into());
            return;
        }
        let draft = self.draft.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        self.screen = match thread::Builder::new()
            .name("preflop table".into())
            .spawn(move || draft.solve(&flag))
        {
            Ok(handle) => Screen::Running(Job { cancel, handle }),
            Err(_) => Screen::Error("Could not start the table worker. Try again.".into()),
        };
        self.editing = matches!(self.screen, Screen::Error(_));
    }

    fn poll(&mut self) {
        if matches!(&self.screen, Screen::First) {
            self.start();
        }
        if matches!(&self.screen, Screen::Running(job) if job.handle.is_finished()) {
            let Screen::Running(job) = std::mem::take(&mut self.screen) else {
                unreachable!()
            };
            let result = job.handle.join();
            self.screen = if job.cancel.load(Ordering::Relaxed) {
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
            self.editing = matches!(self.screen, Screen::Error(_));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        self.poll();
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("preflop table").max_rect(body));
        let row = body.with_max_y(body.top() + 34.);
        let area = body.with_min_y(row.bottom() + gap);
        let end = row.with_min_x(row.right() - 124.);
        label(
            ui,
            pos2(row.left() + 279., row.center().y),
            "After preflop, live hands go to showdown without betting, even with chips left.",
            14.,
            MUTED,
        );
        if let Screen::Running(job) = &self.screen {
            heading(ui, row.left_center(), "Building exact study…", 17., TEXT);
            if job.cancel.load(Ordering::Relaxed) {
                label(ui, end.left_center(), "Stopping…", 15., GOLD);
            } else if button(ui, end, "Cancel", Some(GOLD)) {
                job.cancel.store(true, Ordering::Relaxed);
            }
            panel(ui, area);
            heading(
                ui,
                area.min + vec2(22., 32.),
                "Checking deals and training the table",
                19.,
                TEXT,
            );
            label(
                ui,
                area.min + vec2(22., 65.),
                "You can switch tools while this runs.",
                15.,
                MUTED,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(32));
            return;
        }
        for (i, title) in ["Shove or fold", "Unequal stacks"].into_iter().enumerate() {
            let tile = rect(row.left() + i as f32 * 134., row.top(), 126., 34.);
            if button(
                ui,
                tile,
                title,
                (self.draft.preset == Some(i)).then_some(BLUE),
            ) {
                self.draft = Draft::preset(i);
                self.start();
                ui.ctx().request_discard("Load table study");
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
            let (changed, run) = self.draft.edit(ui, area, gap, error);
            if changed {
                self.draft.preset = None;
                self.screen = Screen::Edited;
                ui.ctx().request_discard("Discard old table strategy");
            }
            if run {
                self.start();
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
