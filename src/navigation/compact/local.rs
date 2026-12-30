//! One private Compact checkpoint on macOS. Use a dedicated local directory
//! without symlinks. Operations take a nonblocking directory lock. Run them
//! on a worker. Only cooperating callers and trusted storage are supported.
//!
//! Keep the original Setup JSON intact when starting the session. On reopen,
//! validate that recipe and build the same tree before calling [restore].
//! [preview_study] and [save_study] opt into a separate format that can
//! survive compatible app updates. Keep recipes versioned and the two kinds
//! of checkpoint in separate directories. Both use [restore] and [remove].
//! Apply the verified measurement's current cap and target to the draft.
//! Checksums detect accidental damage. Never import these files.
//!
//! ```no_run
//! use std::{ops::ControlFlow::Break, path::Path};
//! use wsolver::{navigation::{Tree, local}, postflop::{sharing::Mode, update::Schedule}};
//! # fn example(dir: &Path) -> Result<(), String> {
//! let cancel = &false.into();
//! let recipe = wsolver::DEMO.as_bytes(); // This caller keeps Spot JSON.
//! let tree = Tree::new(wsolver::from_json(recipe)?)?;
//! let mut live = tree.compact_session(Schedule::Stock, Mode::Physical, cancel)?;
//! live.advance(80, 0., cancel, |_| Break(()))?;
//! local::save(dir, None, recipe, &live, cancel)?;
//! drop(live);
//! let entry = local::preview(dir)?.ok_or("missing checkpoint")?;
//! let tree = Tree::new(wsolver::from_json(&entry.info()?.recipe)?)?;
//! let (live, step) = local::restore(dir, &entry, tree, cancel)?;
//! # Ok(())
//! # }
//! ```
mod disk;
mod envelope;

use super::{CompactSession, CompactStep, Mode, Tree};
use crate::{
    Stop,
    postflop::{
        CheckpointScope, SessionStop,
        update::{Method, Schedule},
    },
};
use disk::{CHANGED, Directory, Revision};
use std::{
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

/// Maximum length of the caller's opaque original recipe.
pub const MAX_RECIPE_BYTES: usize = 2 << 20;

/// A reviewed generation. Keep this value for explicit replacement or removal.
pub struct Entry {
    scope: CheckpointScope,
    id: Revision,
    info: Result<Info, &'static str>,
}

/// Bounded preview. Only [restore] verifies the full learned state.
#[derive(PartialEq)]
pub struct Info {
    pub recipe: Vec<u8>,
    /// Original update rule. Validate it against the application recipe.
    pub method: Method,
    pub requested: Mode,
    pub storage: Mode,
    pub active_seconds: f64,
    pub cap: u32,
    /// Target and measured mean gain are percentages of the starting pot.
    pub target: f32,
    pub round: u32,
    pub gap_pct: f64,
    pub stopped: SessionStop,
    /// Total file length including the recipe.
    pub bytes: u64,
    pub max_memory_mb: usize,
    pub live_bytes: usize,
}

impl Entry {
    /// An incompatible or damaged WSolver file can still be removed.
    pub fn info(&self) -> Result<&Info, String> {
        self.info.as_ref().map_err(|e| (*e).into())
    }
}

/// Read only the bounded recipe and fixed metadata. An absent slot returns
/// `None` without creating any directories.
pub fn preview(dir: &Path) -> Result<Option<Entry>, String> {
    preview_for(dir, CheckpointScope::Build)
}

/// Inspect a private checkpoint made with [save_study]. An unrecognized
/// model or format never offers a usable recipe.
pub fn preview_study(dir: &Path) -> Result<Option<Entry>, String> {
    preview_for(dir, CheckpointScope::Study)
}

fn preview_for(dir: &Path, scope: CheckpointScope) -> Result<Option<Entry>, String> {
    let Some(dir) = Directory::lock(dir, false)? else {
        return Ok(None);
    };
    let Some((file, id)) = dir.slot()? else {
        return Ok(None);
    };
    let info = envelope::read(scope, &file, id.bytes);
    dir.check(Some(&id))?;
    Ok(Some(Entry { scope, id, info }))
}

/// Create a same-build Stock save in an empty slot. Only pass `Some` after confirming replacement of
/// that exact preview. The caller supplies the original recipe unchanged.
/// The Mac solver budget may be at most 2048 MiB. Allow extra disk space for
/// the previous file until the new file is published.
/// A folder sync error after publication requires a refresh.
pub fn save(
    dir: &Path,
    replace: Option<&Entry>,
    recipe: &[u8],
    live: &CompactSession,
    cancel: &AtomicBool,
) -> Result<(), String> {
    save_for(CheckpointScope::Build, dir, replace, recipe, live, cancel)
}

/// As [save], but support every Compact method and later Mac builds with matching format,
/// numeric revision, platform, mode, layout and measured policy. Only
/// replace an entry from [preview_study]. Keep the original recipe.
pub fn save_study(
    dir: &Path,
    replace: Option<&Entry>,
    recipe: &[u8],
    live: &CompactSession,
    cancel: &AtomicBool,
) -> Result<(), String> {
    save_for(CheckpointScope::Study, dir, replace, recipe, live, cancel)
}

fn save_for(
    scope: CheckpointScope,
    dir: &Path,
    replace: Option<&Entry>,
    recipe: &[u8],
    live: &CompactSession,
    cancel: &AtomicBool,
) -> Result<(), String> {
    check(cancel)?;
    if !(1..=MAX_RECIPE_BYTES).contains(&recipe.len()) {
        return Err("Provide the original checkpoint setup within 2 MiB.".into());
    }
    let (spot, m) = live.checkpoint_info()?;
    if scope == CheckpointScope::Build && m.method != Method::Standard(Schedule::Stock) {
        return Err("Use save_study for methods other than Stock.".into());
    }
    if spot.max_memory_mb > envelope::MAX_MIB as usize {
        return Err("Local checkpoints support at most 2048 MiB.".into());
    }
    if let Some(entry) = replace {
        if entry.scope != scope {
            return Err(CHANGED.into());
        }
        entry.info()?;
    }
    let dir = Directory::lock(dir, replace.is_none())?.ok_or(CHANGED)?;
    let prior = replace.map(|e| &e.id);
    dir.check(prior)?;
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let stage = dir.stage(stamp)?;
    envelope::write(scope, &stage.file, stamp, recipe, live, cancel)?;
    check(cancel)?;
    stage
        .file
        .sync_all()
        .map_err(|_| "Could not sync the staged checkpoint. Check free space.")?;
    check(cancel)?;
    stage.publish(prior)
}

/// Reopen a reviewed checkpoint with its original checked
/// tree. The returned navigator has a fresh owner and an audited step.
pub fn restore(
    dir: &Path,
    entry: &Entry,
    tree: Tree,
    cancel: &AtomicBool,
) -> Result<(CompactSession, CompactStep), String> {
    check(cancel)?;
    let info = entry.info()?;
    let dir = Directory::lock(dir, false)?.ok_or(CHANGED)?;
    let (mut file, id) = dir.slot()?.ok_or(CHANGED)?;
    if tree.spot().max_memory_mb != info.max_memory_mb {
        return Err("Use the checkpoint’s original solver budget.".into());
    }
    if id != entry.id || &envelope::read(entry.scope, &file, id.bytes)? != info {
        return Err(CHANGED.into());
    }
    let offset = envelope::offset(info);
    file.seek(SeekFrom::Start(offset)).map_err(|_| CHANGED)?;
    let reader = file.take(info.bytes - offset - 8);
    let (live, step) = tree.restore_scoped(reader, info.requested, entry.scope, cancel)?;
    let (_, measured) = live.checkpoint_info()?;
    if live.estimated_bytes() != info.live_bytes
        || measured.method != info.method
        || measured.storage != info.storage
        || measured.requested != info.requested
        || measured.max_iterations != info.cap
        || measured.target_exploitability != info.target
        || measured.progress.iterations != info.round
        || measured.progress.mean_gain_pct != info.gap_pct
        || measured.stopped != info.stopped
        || live.active_seconds() < info.active_seconds
    {
        return Err("Checkpoint disagrees with the restored measurement.".into());
    }
    dir.check(Some(&id))?;
    check(cancel)?;
    Ok((live, step))
}

/// Remove only the explicitly confirmed generation, including a recognized
/// older or damaged checkpoint. Unrelated files never yield an [Entry].
pub fn remove(dir: &Path, entry: &Entry) -> Result<(), String> {
    Directory::lock(dir, false)?
        .ok_or(CHANGED)?
        .remove(&entry.id)
}

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Checkpoint cancelled.".into())
    } else {
        Ok(())
    }
}
