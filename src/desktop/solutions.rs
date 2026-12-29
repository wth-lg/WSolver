//! Explicit solution storage. One Library operation at a time, off the UI thread.
mod files;
pub(super) use files::decision;
mod filters;
mod view;
use super::{
    model::{Setup, Study},
    store::Saved,
};
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};
use wsolver::navigation::Solved;

pub(super) use view::{Shortcut, View};

pub(super) struct Job<T>(Receiver<Result<T, String>>);

impl<T: Send + 'static> Job<T> {
    fn start(ctx: &Context, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
        Self(rx)
    }

    pub fn poll(&self, ctx: &Context) -> Option<Result<T, String>> {
        match self.0.try_recv() {
            Ok(value) => Some(value),
            Err(TryRecvError::Disconnected) => Some(Err(
                "Library operation stopped. Refresh and try again.".into(),
            )),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                None
            }
        }
    }
}

pub(super) fn save(ctx: &Context, saved: Saved, solved: Arc<Solved>) -> Job<()> {
    Job::start(ctx, move || files::save(saved, &solved))
}
