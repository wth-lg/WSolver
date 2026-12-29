//! Fixed slots in the private Solutions directory. A file holds a version,
//! checksum, creation time, length-prefixed Saved JSON and a solver snapshot.
//! The listing previews the setup. Reopening checks the report against it.
pub(super) mod pin;
pub(super) mod portable;
#[cfg(target_os = "macos")]
mod publish;

use super::super::{
    model::{Setup, Study, chips, display_chips, menus::STREETS, receive, schedule_name},
    store::{self, Saved},
};
use chop_solver::cards::{Card, card_name};
#[cfg(target_os = "macos")]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use wsolver::navigation::{MAX_SNAPSHOT_BYTES, Solved};

pub(super) const SLOTS: usize = 16;
const MAGIC: &[u8; 4] = b"WSL\x01";
// Older builds must never open imported results as local Study work.
const SHARED: &[u8; 4] = b"WSF\x01";
const HEADER: usize = 2 << 20;
const MAX_FILE: usize = 32 + HEADER + MAX_SNAPSHOT_BYTES;
const CHANGED: &str = "This solution changed. Refresh the list and try again.";
const INVALID: &str =
    "This file is damaged or incompatible. Open another solution or delete this copy.";
const ACCESS: &str = "Check access to the WSolver Solutions folder on this Mac.";

#[derive(Clone)]
pub(super) struct Preview {
    pub shared: bool,
    pub name: String,
    pub cards: Vec<Card>,
    pub street: &'static str,
    pub method: Option<&'static str>,
    pub pot: Option<f32>,
    pub amounts: String,
    pub decision: String,
    pub board_key: String,
    pub name_key: String,
}

impl Preview {
    // Keep only bounded labels. Even a valid number or board can contain a megabyte of spaces.
    fn new(saved: Saved, cards: Vec<Card>, shared: bool) -> Self {
        let setup = saved.setup;
        let pot = number(&setup.pot);
        let amounts = match (pot, number(&setup.stack), number(&setup.target)) {
            (Some(p), Some(s), Some(t)) => format!(
                "Starting pot {} bb   ·   Stack {} bb   ·   Target gap {}% pot",
                chips(p),
                chips(s),
                chips(t)
            ),
            _ => "Invalid pot, stack or target".into(),
        };
        Self {
            shared,
            street: STREETS[cards.len() - 3],
            method: setup.limits.compact.map(|c| schedule_name(c.schedule())),
            board_key: cards
                .iter()
                .copied()
                .map(card_name)
                .collect::<String>()
                .to_ascii_lowercase(),
            cards,
            name_key: saved.name.to_lowercase(),
            name: saved.name,
            pot,
            amounts,
            decision: decision(&setup.line).unwrap_or_else(|| "Unknown action line".into()),
        }
    }
}

fn number(raw: &str) -> Option<f32> {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite() && *n > 0.)
}

pub(in crate::desktop) fn decision(line: &[String]) -> Option<String> {
    if line.is_empty() {
        return Some("Start of street   ·   Out of position to act".into());
    }
    let mut actions = Vec::new();
    for key in line {
        actions.push(match key.as_str() {
            "check" => "Check".into(),
            "allin" => "All-in".into(),
            _ => {
                let (kind, raw) = key.split_once(':')?;
                let amount = display_chips(number(raw)?);
                match kind {
                    "bet" => format!("Bet {amount} bb"),
                    "raise" => format!("Raise to {amount} bb"),
                    _ => return None,
                }
            }
        });
    }
    let seat = if line.len().is_multiple_of(2) {
        "Out of position"
    } else {
        "In position"
    };
    Some(format!("{}   ·   {seat} to act", actions.join("  ›  ")))
}

#[derive(Clone)]
pub(super) struct Entry {
    pub slot: usize,
    pub size: usize,
    pub preview: Option<Preview>,
    pub revision: Option<u64>,
}

fn folder(create: bool) -> Result<PathBuf, String> {
    let root = store::directory()?;
    let dir = root.join("Solutions");
    for path in [&root, &dir] {
        match path.symlink_metadata() {
            Ok(m) if m.is_dir() => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if create {
                    let mut builder = DirBuilder::new();
                    #[cfg(unix)]
                    builder.mode(0o700);
                    builder.recursive(true).create(path).map_err(|_| ACCESS)?;
                }
            }
            _ => return Err(ACCESS.into()),
        }
    }
    Ok(dir)
}

fn path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("solution-{slot:02}.wsol"))
}

fn lock(dir: &Path) -> Result<File, String> {
    let file = File::open(dir).map_err(|_| ACCESS)?;
    file.try_lock()
        .map_err(|_| "Solutions are busy. Try again in a moment.")?;
    Ok(file)
}

// Damage detection for the envelope, including the selected line and name.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= MAX_FILE as u64 => m,
        _ => return Err(ACCESS.into()),
    };
    read_regular(path, &meta).map(Some)
}

fn read_regular(path: &Path, meta: &fs::Metadata) -> Result<Vec<u8>, String> {
    #[cfg(unix)]
    if meta.nlink() != 1 {
        return Err(ACCESS.into());
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "macos")]
    options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let file = options.open(path).map_err(|_| ACCESS)?;
    let opened = file.metadata().map_err(|_| ACCESS)?;
    #[cfg(unix)]
    if opened.nlink() != 1 || opened.ino() != meta.ino() || opened.dev() != meta.dev() {
        return Err(CHANGED.into());
    }
    if !opened.is_file() || opened.len() != meta.len() {
        return Err(ACCESS.into());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(meta.len() + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ACCESS)?;
    if bytes.len() != meta.len() as usize {
        return Err(CHANGED.into());
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<(Saved, &[u8]), String> {
    // Only ordinary private saves may become a Study or a new public export.
    if bytes.get(12..28) == Some(&[0; 16]) {
        return Err(INVALID.into());
    }
    envelope(bytes, MAGIC)
}

fn envelope<'a>(bytes: &'a [u8], magic: &[u8; 4]) -> Result<(Saved, &'a [u8]), String> {
    let (sum, body) = bytes
        .strip_prefix(magic)
        .and_then(|s| s.split_first_chunk())
        .ok_or(INVALID)?;
    if body.len() < 20 || u64::from_le_bytes(*sum) != checksum(body) {
        return Err(INVALID.into());
    }
    let (len, data) = body[16..].split_first_chunk().ok_or(INVALID)?;
    let len = u32::from_le_bytes(*len) as usize;
    if len > HEADER {
        return Err(INVALID.into());
    }
    let (json, snapshot) = data.split_at_checked(len).ok_or(INVALID)?;
    let saved: Saved = serde_json::from_slice(json).map_err(|_| INVALID)?;
    if !store::valid_name(&saved.name)
        || snapshot.is_empty()
        || snapshot.len() > MAX_SNAPSHOT_BYTES
        || saved.setup.line.len() > wsolver::navigation::MAX_DECISIONS
    {
        return Err(INVALID.into());
    }
    saved.setup.check_size()?;
    Ok((saved, snapshot))
}

fn scan(dir: &Path) -> Vec<Entry> {
    inspect(dir, |_, _, _| {})
}

fn inspect(dir: &Path, mut visit: impl FnMut(usize, &Saved, &[u8])) -> Vec<Entry> {
    let mut entries = Vec::new();
    for slot in 1..=SLOTS {
        let mut entry = Entry {
            slot,
            size: 0,
            revision: None,
            preview: None,
        };
        match read(&path(dir, slot)) {
            Ok(None) => continue,
            Ok(Some(bytes)) => {
                entry.size = bytes.len();
                entry.revision = Some(checksum(&bytes));
                let shared = bytes.starts_with(SHARED);
                let decoded = if shared && bytes.get(12..28) == Some(&[0; 16]) {
                    envelope(&bytes, SHARED)
                } else {
                    decode(&bytes)
                };
                if let Ok((saved, report)) = decoded
                    && let Ok(cards) = saved.setup.cards()
                {
                    visit(slot, &saved, report);
                    entry.preview = Some(Preview::new(saved, cards, shared));
                }
            }
            Err(_) => {}
        }
        entries.push(entry);
    }
    entries
}

pub(super) fn list() -> Result<Vec<Entry>, String> {
    Ok(scan(&folder(false)?))
}

fn current(dir: &Path, entry: &Entry) -> Result<Vec<u8>, String> {
    let data = read(&path(dir, entry.slot))?.ok_or(CHANGED)?;
    if Some(checksum(&data)) != entry.revision {
        return Err(CHANGED.into());
    }
    Ok(data)
}

pub(super) fn reopen(entry: &Entry) -> Result<(Setup, Study), String> {
    let dir = folder(false)?;
    let bytes = current(&dir, entry)?;
    let (saved, snapshot) = decode(&bytes)?;
    let study = saved.setup.restore(snapshot).map_err(|_| INVALID)?;
    // Another window may have changed this entry during validation.
    current(&dir, entry)?;
    Ok((saved.setup, study))
}

pub(super) fn delete(entry: &Entry) -> Result<Vec<Entry>, String> {
    let dir = folder(false)?;
    let _lock = lock(&dir)?;
    current(&dir, entry)?;
    fs::remove_file(path(&dir, entry.slot)).map_err(|_| ACCESS)?;
    Ok(scan(&dir))
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

fn encode(saved: &Saved, snapshot: &[u8], stamp: u128) -> Result<Vec<u8>, String> {
    let json = serde_json::to_vec(saved).map_err(|_| INVALID)?;
    if json.len() > HEADER {
        return Err("The solution setup exceeds 2 MiB. Shorten the input text.".into());
    }
    let mut bytes = Vec::with_capacity(32 + json.len() + snapshot.len());
    bytes.extend(MAGIC);
    bytes.extend([0; 8]);
    bytes.extend(stamp.to_le_bytes());
    bytes.extend((json.len() as u32).to_le_bytes());
    bytes.extend(json);
    bytes.extend(snapshot);
    let sum = checksum(&bytes[12..]);
    bytes[4..12].copy_from_slice(&sum.to_le_bytes());
    Ok(bytes)
}

pub(super) fn save(saved: Saved, solved: &Solved) -> Result<(), String> {
    if !store::valid_name(&saved.name) {
        return Err("Enter a name of up to 64 characters.".into());
    }
    saved.setup.check_size()?;
    let bytes = encode(&saved, &saved.setup.snapshot(solved)?, stamp())?;
    let dir = folder(true)?;
    let _lock = lock(&dir)?;
    let entries = scan(&dir);
    let slot = available(&entries, &saved.name)?;
    write_slot(&dir, slot, &bytes)
}

fn available(entries: &[Entry], name: &str) -> Result<usize, String> {
    let name = name.to_lowercase();
    if entries
        .iter()
        .filter_map(|e| e.preview.as_ref())
        .any(|p| p.name.to_lowercase() == name)
    {
        return Err("That solution name is taken. Choose another name.".into());
    }
    (1..=SLOTS)
        .find(|i| !entries.iter().any(|e| e.slot == *i))
        .ok_or_else(|| "Saved solutions are full. Delete a solution first.".into())
}

fn write_slot(dir: &Path, slot: usize, bytes: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return publish::publish(&path(dir, slot), bytes, None);
    #[cfg(not(target_os = "macos"))]
    {
        let temp = dir.join(format!(".{}.tmp", stamp()));
        let mut file = store::private_file()
            .create_new(true)
            .open(&temp)
            .map_err(|_| ACCESS)?;
        let result = file
            .write_all(bytes)
            .and_then(|()| file.sync_all())
            .and_then(|()| fs::hard_link(&temp, path(dir, slot)));
        let _ = fs::remove_file(temp);
        result.map_err(|_| ACCESS.into())
    }
}

/// Hold exactly one bounded file through the review, never the restored Study.
pub(super) struct Prepared {
    entry: Entry,
    original: Vec<u8>,
    pub summary: String,
}

pub(super) fn prepare(entry: Entry) -> Result<Prepared, String> {
    let original = current(&folder(false)?, &entry)?;
    let (saved, snapshot) = decode(&original)?;
    receive::check_budget(&saved.setup.limits)?;
    // Advanced menus bypass the simple bet field. Do not carry arbitrary text in it.
    if saved.setup.menus.is_some()
        && !saved.setup.bets.is_empty()
        && saved.setup.bets.split(',').any(|s| number(s).is_none())
    {
        return Err(INVALID.into());
    }
    let study = saved.setup.restore(snapshot).map_err(|_| INVALID)?;
    let canonical = match saved.setup.limits.compact {
        None => study.solved.snapshot(),
        Some(_) => study.solved.compact_snapshot(),
    }
    .map_err(|_| INVALID)?;
    if canonical != snapshot {
        return Err(INVALID.into());
    }
    let summary = measurement(study.stopped, study.iterations, study.gap);
    let prepared = Prepared {
        entry,
        original,
        summary,
    };
    prepared.check()?;
    Ok(prepared)
}

pub(super) fn measurement(stopped: wsolver::Stop, iterations: u32, gap: f64) -> String {
    let status = match stopped {
        wsolver::Stop::Target => "Target met",
        wsolver::Stop::Iterations => "Provisional · Round limit",
        wsolver::Stop::Deadline => "Provisional · Time limit",
    };
    let gap = if gap > 0. && gap < 0.001 {
        "<0.001".to_string()
    } else {
        format!("{:.3}", gap)
    };
    format!("{status}   ·   Round {iterations}   ·   Gap {gap}% of pot")
}

impl Prepared {
    fn check(&self) -> Result<(), String> {
        if current(&folder(false)?, &self.entry)? != self.original {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    pub fn preview(&self) -> &Preview {
        self.entry
            .preview
            .as_ref()
            .expect("only readable solutions can be selected")
    }

    pub fn slot(&self) -> usize {
        self.entry.slot
    }

    #[cfg(not(target_os = "macos"))]
    pub fn export(self, _: String, _: PathBuf) -> Result<(), String> {
        Err("Export is available on macOS.".into())
    }

    #[cfg(target_os = "macos")]
    pub fn export(self, name: String, destination: PathBuf) -> Result<(), String> {
        if !valid_export_name(&name)
            || !destination.is_absolute()
            || destination
                .extension()
                .is_none_or(|s| !s.eq_ignore_ascii_case("wsol"))
        {
            return Err("Choose a new filename ending in .wsol.".into());
        }
        let (mut saved, snapshot) = decode(&self.original)?;
        saved.name = name;
        let bytes = encode(&saved, snapshot, 0)?;
        let library = lock(&folder(false)?)?;
        publish::publish(&destination, &bytes, Some((&library, &self)))
    }
}

pub(super) fn valid_export_name(name: &str) -> bool {
    store::valid_name(name)
        && name.is_ascii()
        && !name.starts_with('.')
        && !name.contains(['/', ':', '\\'])
}
