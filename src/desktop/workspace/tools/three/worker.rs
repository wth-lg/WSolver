//! Keep the job slot until the thread exits, even when a cancelled result is discarded.
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};
pub(super) struct Worker<T> {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Result<T, String>>>,
}

impl<T: Send + 'static> Worker<T> {
    pub fn start(
        task: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = thread::Builder::new()
            .name("three-seat river".into())
            .spawn(move || task(&flag))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }

    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn poll(slot: &mut Option<Self>) -> Option<Result<T, String>> {
        if !slot.as_ref()?.thread.as_ref()?.is_finished() {
            return None;
        }
        let mut job = slot.take()?;
        let result = job
            .thread
            .take()?
            .join()
            .unwrap_or_else(|_| Err("The three-way worker stopped.".into()));
        (!job.stop.load(Ordering::Relaxed)).then_some(result)
    }
}

impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
