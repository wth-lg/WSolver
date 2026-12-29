//! Deliver background work and the native panel reply on the UI thread.
#[cfg(target_os = "macos")]
pub(super) mod picker;

use eframe::egui::Context;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

pub(super) struct Job<T>(Receiver<Result<T, String>>);

impl<T: Send + 'static> Job<T> {
    pub(super) fn start(
        ctx: &Context,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        // If macOS cannot allocate a worker, the disconnected channel reports failure.
        let _ = thread::Builder::new().spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
        Self(rx)
    }

    pub fn poll(&self, ctx: &Context) -> Option<Result<T, String>> {
        match self.0.try_recv() {
            Ok(value) => Some(value),
            Err(TryRecvError::Disconnected) => {
                Some(Err("The operation stopped. Please try again.".into()))
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                None
            }
        }
    }
}
