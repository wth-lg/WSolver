//! Only the image chosen in this operation can complete its job.
use super::*;
use crate::desktop::jobs::Job;
use icm::sheet::{layout::Reading, picture::Picture, vision};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) struct Read {
    pub image: ColorImage,
    pub reading: Reading,
}

pub(super) struct Task {
    stop: Arc<AtomicBool>,
    job: Job<Read>,
}

impl Drop for Task {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

// A cancelled native call can still be running. Hold the slot on the
// worker until its pixels and the synchronous Vision request are gone.
static BUSY: AtomicBool = AtomicBool::new(false);
struct Slot;

impl Drop for Slot {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

impl Task {
    pub fn start(ctx: &Context, file: PathBuf) -> Result<Self, String> {
        if BUSY.swap(true, Ordering::Acquire) {
            return Err(
                "The last image is still closing. Try again shortly or paste the table.".into(),
            );
        }
        let slot = Slot;
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let job = Job::start(ctx, move || {
            let _slot = slot;
            if cancel.load(Ordering::Relaxed) {
                return Err("Read cancelled.".into());
            }
            let picture = Picture::open(&file)?;
            let reading = vision::recognize(&picture, &cancel)?.ok_or("Read cancelled.")?;
            let image = ColorImage::from_rgb(picture.size(), picture.rgb());
            Ok(Read { image, reading })
        });
        Ok(Self { stop, job })
    }

    pub fn poll(&self, ctx: &Context) -> Option<Result<Read, String>> {
        self.job.poll(ctx)
    }
}
