//! Explicit solution storage. One Library operation at a time, off the UI thread.
mod files;
pub(super) use files::decision;
mod filters;
mod view;
pub(super) use super::jobs::Job;
use super::{
    model::{Setup, Study},
    store::Saved,
};
use eframe::egui::*;
use std::sync::Arc;
use wsolver::navigation::Solved;

pub(super) use view::{Shortcut, View};

pub(super) fn save(ctx: &Context, saved: Saved, solved: Arc<Solved>) -> Job<()> {
    Job::start(ctx, move || files::save(saved, &solved))
}
