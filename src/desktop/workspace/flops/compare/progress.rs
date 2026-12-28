//! Keep updates attached to the displayed revision. Only replace the result
//! when the worker has rebuilt the confirmed bytes.
use super::{
    Data, Results, View,
    update::{Counts, Job},
};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::{
    sync::{atomic::Ordering::Relaxed, mpsc::TryRecvError},
    time::Duration,
};
use wsolver::reports::flops::strategy::resume::Pass;

pub(super) fn controls(ui: &Ui, top: Rect, result: &Results, busy: bool) -> Option<Pass> {
    let entry = result.reopened.as_ref()?;
    let counts = Counts::of(result);
    let at = top.left_bottom() + vec2(16., -31.);
    let remaining = if counts.left > 0. && counts.left < 0.01 {
        "<0.01".into()
    } else {
        format!("{:.2}", counts.left)
    };
    let text = format!(
        "{} measured · {} at target · {} blocked · {} pending · {} used · {remaining} s left",
        counts.measured,
        counts.qualified,
        counts.blocked,
        counts.pending,
        super::solve_time(result.set.batch().seconds)
    );
    let hint = if counts.blocked == result.set.batch().runs.len() {
        "The ranges block every selected board. Edit picks to start a new comparison."
    } else if counts.pending + counts.misses == 0 {
        "All playable flops reached the target. Press I to inspect a row."
    } else if counts.left == 0. {
        "Time used up. Run again starts a new comparison."
    } else if busy {
        "Wait for Study to finish before updating this report."
    } else if counts.misses > 0 {
        "Saves each board here. Retry each miss or error once and keep the lower gap."
    } else {
        "Continue saves each new board here. Press I to inspect a row."
    };
    heading(ui, at, &text, 14., MINT);
    label(ui, at + vec2(0., 18.), hint, 13., MUTED);
    readout(
        ui,
        rect(at.x, at.y - 9., 520., 36.),
        "saved progress",
        || format!("{text}. {hint} Only complete flops add chance × reach."),
    );
    if !ui.is_enabled() || busy || counts.left == 0. {
        return None;
    }
    let right = top.right() - 158.;
    // The two actions keep separate positions and identities across updates.
    let clicked = |offset, width, label: &str, color| {
        let area = rect(right - offset, top.bottom() - 38., width, 32.);
        let button = keyed_button(ui, area, label, color, (entry, label));
        button.widget_info(|| WidgetInfo::labeled(Role::Button, button.enabled(), label));
        button.clicked()
    };
    if counts.pending > 0 && clicked(152., 152., "Continue pending", Some(MINT)) {
        return Some(Pass::Pending);
    }
    if counts.misses > 0 && clicked(282., 120., "Retry misses", None) {
        return Some(Pass::Retry);
    }
    None
}

impl View {
    pub(super) fn poll_update(&mut self, ui: &mut Ui, data: &Data) {
        let ctx = ui.ctx().clone();
        if let Some(job) = &self.updating {
            let reply = match job.rx.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Disconnected) => {
                    Err("Update stopped. Reopen to see the last saved board.".into())
                }
                Err(TryRecvError::Empty) => {
                    job.progress(&ctx, data.setup.limits.compact.is_some());
                    ui.disable();
                    return;
                }
            };
            self.updating = None;
            if let Some(Ok(results)) = &mut self.result {
                match reply {
                    Ok(update) => {
                        let mut next = Results::new(update.comparison);
                        next.by = results.by;
                        next.regroup(self.decision);
                        next.focus = results.focus;
                        next.marker = Some(format!(
                            "{} · {}",
                            update.status,
                            update.entry.name.as_deref().unwrap_or_default()
                        ));
                        next.reopened = Some(update.entry);
                        *results = next;
                        self.notice = update.notice;
                    }
                    Err(e) => self.notice = Some(e),
                }
            }
            if self.notice.is_some()
                && let Some(Ok(results)) = &mut self.result
            {
                results.reopened = None;
            }
            ui.disable();
            ctx.request_discard("Refresh saved comparison");
        }
        if let Some(message) = &self.notice {
            let modal = Modal::new(Id::unique("report update stopped")).show(&ctx, |ui| {
                ui.set_width(405.);
                ui.heading("Report update stopped");
                ui.label(message);
                ui.add_sized([146., 34.], Button::new("Back to report"))
                    .clicked()
            });
            if modal.inner || modal.should_close() {
                self.notice = None;
                ctx.request_discard("Return to comparison");
            }
            ui.disable();
        }
    }
}

impl Job {
    fn progress(&self, ctx: &Context, compact: bool) {
        let saved = self.signals.saved.load(Relaxed);
        let frame = Frame::new().fill(PANEL).corner_radius(16).inner_margin(24);
        Modal::new(Id::unique("updating saved report"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(420.);
                ui.spacing_mut().item_spacing = vec2(10., 12.);
                ui.heading("Updating saved report");
                let progress = format!("{saved} of {} attempts saved", self.total);
                ui.label(RichText::new(progress).color(MINT).size(16.));
                ui.add(ProgressBar::new(saved as f32 / self.total as f32).fill(MINT));
                if saved == self.total {
                    ui.label("Preparing the saved decisions and practice hands…");
                } else if self.signals.cancel.load(Relaxed) {
                    ui.label("Stopping and keeping completed boards…");
                } else {
                    ui.label(if compact {
                        "Cancel interrupts this solve. Finished boards stay saved."
                    } else {
                        "Native finishes the current solve before stopping."
                    });
                    ui.horizontal(|ui| {
                        if self.signals.pause.load(Relaxed) {
                            ui.label("Pausing after this board…");
                        } else if ui
                            .add_sized([174., 36.], Button::new("Pause after board"))
                            .clicked()
                        {
                            self.signals.pause.store(true, Relaxed);
                        }
                        if ui.add_sized([110., 36.], Button::new("Cancel")).clicked()
                            || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
                        {
                            self.signals.cancel.store(true, Relaxed);
                        }
                    });
                }
            });
        ctx.request_repaint_after(Duration::from_millis(70));
    }
}
