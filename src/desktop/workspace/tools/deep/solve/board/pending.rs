//! Run a read-only check on a frozen fit. Finish cancellation
//! before allowing another check to start on this screen.
use super::super::{Arc, AtomicBool, Builder, Duration, JoinHandle, Ordering};
use super::*;

pub(super) enum Work<T> {
    Active(Arc<AtomicBool>, Option<JoinHandle<Result<T, String>>>),
    Done(Box<T>),
    Error(String),
}

impl<T> Drop for Work<T> {
    fn drop(&mut self) {
        if let Self::Active(stop, _) = self {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

impl<T: Send + 'static> Work<T> {
    pub(super) fn start(
        work: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        match Builder::new()
            .name("Board check".into())
            .spawn(move || work(&flag))
        {
            Ok(thread) => Self::Active(stop, Some(thread)),
            Err(e) => Self::Error(e.to_string()),
        }
    }

    /// True when the caller should close the check.
    pub(super) fn update(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        msg: &str,
        back: &str,
    ) -> bool {
        let go = head.with_min_x(head.right() - 196.);
        let escape = key(ui, Key::Escape);
        if let Self::Active(stop, thread) = self {
            if button(ui, go, "Cancel", None) || escape {
                stop.store(true, Ordering::Relaxed);
            }
            let stopped = stop.load(Ordering::Relaxed);
            if thread.as_ref().unwrap().is_finished() {
                let result = thread.take().unwrap().join();
                if stopped {
                    return true;
                }
                *self = match result {
                    Ok(Ok(x)) => Self::Done(Box::new(x)),
                    Ok(Err(e)) => Self::Error(e),
                    Err(_) => Self::Error(
                        "The check stopped. Your original prices are still available.".into(),
                    ),
                };
                ui.ctx().request_discard("Show results of the board check");
            } else {
                panel(ui, area);
                let text = if stopped { "Stopping…" } else { msg };
                paragraph(ui, area.shrink(28.), text, TEXT);
                readout(ui, area, "board check progress", || text.into());
                ui.ctx().request_repaint_after(Duration::from_millis(35));
            }
            return false;
        }
        if button(ui, go, back, None) || escape {
            return true;
        }
        if let Self::Error(e) = self {
            panel(ui, area);
            paragraph(ui, area.shrink(28.), e.as_str(), CORAL);
            readout(ui, area, "check failed", || e.clone());
        }
        false
    }
}
