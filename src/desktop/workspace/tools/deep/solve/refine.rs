use super::{Answer, Values, key};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{Builder, JoinHandle},
    time::Duration,
};

pub(super) enum Update {
    Running(Arc<AtomicBool>, JoinHandle<Result<Option<Values>, String>>),
    Failed(String),
}
impl Drop for Answer {
    fn drop(&mut self) {
        if let Some(Update::Running(stop, _)) = &self.pending {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

fn start(a: &Answer) -> Update {
    let stop = Arc::new(AtomicBool::new(false));
    let token = stop.clone();
    let fit = a.profile.clone();
    let id = a.check.chart.hands[a.selection].representative;
    // Interval zero priced the original Kc Qd. Reserve one more
    // independent interval per class in stable chart order.
    let begin = a.check.test.end + 65536 * (1 + a.selection as u64);
    match Builder::new().name("Preflop price".into()).spawn(move || {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(fit.options().threads)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(fit
            .pricing(&[])?
            .estimate(id, begin, 65536, &pool, &token)?)
    }) {
        Ok(job) => Update::Running(stop, job),
        Err(e) => Update::Failed(e.to_string()),
    }
}

pub(super) fn show(ui: &Ui, head: Rect, a: &mut Answer) -> bool {
    let pos = pos2(head.left() + 170., head.center().y);
    if let Some(work) = a.pending.take() {
        let end = head.with_min_x(head.right() - 151.);
        match work {
            Update::Running(stop, job) => {
                if job.is_finished() {
                    let value = job
                        .join()
                        .unwrap_or_else(|_| Err("Price calculation stopped.".into()));
                    if !stop.load(Ordering::Relaxed) {
                        match value {
                            Ok(Some(v)) => a.refined[a.selection] = Some(v),
                            Err(e) => a.pending = Some(Update::Failed(e)),
                            Ok(None) => {}
                        }
                    }
                    ui.ctx().request_discard("Updated the selected hand");
                } else {
                    if button(ui, end, "Stop pricing", None) || key(ui, Key::Escape) {
                        stop.store(true, Ordering::Relaxed);
                    }
                    let note = "Pricing on 65,536 new deals…";
                    label(ui, pos, note, 15., GOLD);
                    readout(
                        ui,
                        head.with_max_x(end.left()).with_min_x(pos.x),
                        "in progress",
                        || note.into(),
                    );
                    a.pending = Some(Update::Running(stop, job));
                    ui.ctx().request_repaint_after(Duration::from_millis(25));
                }
            }
            Update::Failed(e) => {
                let text = head.with_min_x(pos.x).with_max_x(end.left() - 10.);
                paragraph(ui, text, &e, CORAL);
                readout(ui, text, "pricing error", || e.clone());
                if button(ui, end, "Dismiss", None) || key(ui, Key::Escape) {
                    ui.ctx().request_discard("Keep preview");
                } else {
                    a.pending = Some(Update::Failed(e));
                }
            }
        }
        return true;
    }
    if a.selection != a.row && a.refined[a.selection].is_none() {
        let update = rect(head.right() - 506., head.top(), 158., head.height());
        if button(ui, update, "Refine prices", Some(GOLD)) || key(ui, Key::R) {
            a.pending = Some(start(a));
            ui.ctx().request_discard("Extra deals for one hand");
            return true;
        }
    }
    false
}
