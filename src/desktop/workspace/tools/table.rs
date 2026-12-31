mod folded;
pub(super) mod hands;
mod late;
mod limps;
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
pub(super) use streets::ChartVisit;

#[derive(Clone, Copy, Debug, Hash)]
pub(super) enum Lesson {
    Flop,
    Through,
    Call,
    Joint,
}

struct Job<T> {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<Result<T, String>>,
}

#[derive(Default)]
pub(super) struct Table {
    draft: Draft,
    payouts: Payouts,
    screen: Screen<Study>,
    late: late::Lesson,
    limps: limps::Panel,
    squeeze: limps::Squeeze,
    flop_drill: Option<limps::Squeeze>,
    through_drill: Option<limps::Squeeze>,
    call_drill: Option<limps::Squeeze>,
    joint_study: Option<limps::Squeeze>,
    saved_drills: Option<Box<limps::Shelf>>,
    wide: sampled::Wide,
    defense: sampled::Defense,
    explorer: streets::Panel,
    flops: Option<Box<streets::Panel>>,
    cash: Option<Box<streets::Panel>>,
    folded: Option<Screen<folded::Lesson>>,
    refocus_folded: bool,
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
    Cash,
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
        self.limps.stop();
        if let Some(screen) = &self.folded {
            screen.stop();
        }
        self.explorer.stop();
        for panel in self.flops.iter().chain(&self.cash) {
            panel.stop();
        }
    }
}

impl Table {
    pub(super) fn open_raise_sizes(&mut self) {
        self.limps.request_sizes();
    }

    pub(super) fn limps(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let mut view = ui.new_child(UiBuilder::new().id_salt("six-seat limps").max_rect(body));
        limps::show(&mut view, body, gap, &mut self.limps);
    }
    pub(super) fn refresh_drills(&mut self) {
        if let Some(saved) = &mut self.saved_drills {
            saved.refresh()
        }
    }
    pub(super) fn saved_drills(&mut self, ui: &mut Ui, body: Rect) {
        let mut view = ui.new_child(
            UiBuilder::new()
                .id_salt("saved postflop drills")
                .max_rect(body),
        );
        self.saved_drills
            .get_or_insert_with(|| Box::new(limps::Shelf::open()))
            .show(&mut view, body);
    }
    pub(super) fn flop_drill(&mut self, ui: &mut Ui, body: Rect, gap: f32, lesson: Lesson) {
        let mut view = ui.new_child(
            UiBuilder::new()
                .id_salt(("flop drill", lesson))
                .max_rect(body),
        );
        let panel = match lesson {
            Lesson::Flop => &mut self.flop_drill,
            Lesson::Through => &mut self.through_drill,
            Lesson::Joint => &mut self.joint_study,
            Lesson::Call => &mut self.call_drill,
        };
        panel
            .get_or_insert_with(|| limps::Squeeze::after_call(lesson))
            .show(&mut view, body, gap);
    }
    pub(super) fn squeeze(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let mut view = ui.new_child(UiBuilder::new().id_salt("squeeze").max_rect(body));
        self.squeeze.show(&mut view, body, gap);
    }

    pub(super) fn defend(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        self.defense.show(ui, body, gap);
    }

    pub(super) fn focus_late(&mut self) {
        self.late.focus = true;
    }

    pub(super) fn show_late(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let mut view = ui.new_child(UiBuilder::new().id_salt("button and blinds").max_rect(body));
        self.late.show(&mut view, body, gap);
    }

    pub(super) fn caption(&self) -> &'static str {
        if self.folded.is_some() {
            "Six-seat lesson   ·   No rake"
        } else if self.mode == Mode::Cash
            && self.cash.as_ref().is_some_and(|p| p.challenge.is_some())
        {
            "Full deck   ·   No rake"
        } else if matches!(self.mode, Mode::Streets | Mode::Flops | Mode::Cash) {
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
    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, visit: Option<&mut ChartVisit>) {
        let id = if visit.is_some() {
            "chart lesson"
        } else {
            "preflop table"
        };
        let ui = &mut ui.new_child(UiBuilder::new().id_salt(id).max_rect(body));
        let row = body.with_max_y(body.top() + 34.);
        let area = body.with_min_y(row.bottom() + gap);
        let end = row.with_min_x(row.right() - 124.);

        if visit.is_none()
            && let Some(screen) = &mut self.folded
        {
            if folded::show(ui, row, area, gap, screen) {
                screen.stop();
                self.folded = None;
                self.refocus_folded = true;
                ui.ctx().request_discard("Return to Table");
            }
            return;
        }
        if visit.is_some() || matches!(self.mode, Mode::Streets | Mode::Flops | Mode::Cash) {
            let panel = if visit.is_some() || self.mode == Mode::Cash {
                self.cash
                    .get_or_insert_with(|| Box::new(streets::Panel::cash()))
                    .as_mut()
            } else if self.mode == Mode::Flops {
                self.flops
                    .get_or_insert_with(|| Box::new(streets::Panel::flops()))
                    .as_mut()
            } else {
                &mut self.explorer
            };
            if panel.streets(ui, row, area, gap, visit) {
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
        for (mode, title, offset, width, accent) in [
            (Mode::Wide, "Wide ranges", 460., 97., None),
            (Mode::Streets, "All streets", 563., 82., Some(GOLD)),
            (Mode::Flops, "Several flops", 651., 102., None),
            (Mode::Cash, "Blinds to flop", 759., 110., Some(MINT)),
        ] {
            if button(
                ui,
                rect(row.left() + offset, row.top(), width, 34.),
                title,
                accent,
            ) {
                self.mode = mode;
                ui.ctx().request_discard("Open table study");
                return;
            }
        }
        for (i, (title, offset, width)) in [
            ("Shove or fold", 0., 103.),
            ("Unequal stacks", 109., 116.),
            ("Bubble", 231., 60.),
        ]
        .into_iter()
        .enumerate()
        {
            let tile = rect(row.left() + offset, row.top(), width, 34.);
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
            (false, "Chips", 298., 54.),
            (true, "Prizes · ICM", 358., 94.),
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

        // Use the space reserved for Back and Start only at the root.
        let x = if self.editing {
            area.left() + 104.
        } else if matches!(&self.screen, Screen::Ready(study) if study.at_start()) {
            area.right() - 168.
        } else {
            return;
        };
        // egui clears focus on each Escape repeat.
        if self.refocus_folded && !ui.input(|i| i.key_down(Key::Escape)) {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(folded::OPEN)));
            self.refocus_folded = false;
        }
        if button(
            ui,
            rect(x, area.top() + 16., 146., 32.),
            folded::OPEN,
            Some(BLUE),
        ) && !folded::repeated(ui)
        {
            self.folded = Some(Screen::launch(folded::load));
            ui.ctx().request_discard("Open folded cards");
        }
    }
}
