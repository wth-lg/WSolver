//! Fixed slots in the private Solutions directory. A file holds a version,
//! checksum, creation time, length-prefixed Saved JSON and a solver snapshot.
//! The listing previews the setup. Reopening checks the report against it.
use super::super::{
    model::{Setup, Study, chips, display_chips, menus::STREETS, schedule_name},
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
const HEADER: usize = 2 << 20;
const MAX_FILE: usize = 32 + HEADER + MAX_SNAPSHOT_BYTES;
const CHANGED: &str = "This solution changed. Refresh the list and try again.";
const INVALID: &str =
    "This file is damaged or incompatible. Open another solution or delete this copy.";
const ACCESS: &str = "Check access to the WSolver Solutions folder on this Mac.";

#[derive(Clone)]
pub(super) struct Preview {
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
    fn new(saved: Saved, cards: Vec<Card>) -> Self {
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

fn decision(line: &[String]) -> Option<String> {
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
    #[cfg(unix)]
    if meta.nlink() != 1 {
        return Err(ACCESS.into());
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "macos")]
    options.custom_flags(0x0100 | 0x0004); // O_NOFOLLOW | O_NONBLOCK (Darwin)
    let file = options.open(path).map_err(|_| ACCESS)?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err(ACCESS.into());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ACCESS)?;
    if bytes.len() != meta.len() as usize {
        return Err(CHANGED.into());
    }
    Ok(Some(bytes))
}

fn decode(bytes: &[u8]) -> Result<(Saved, &[u8]), String> {
    let (sum, body) = bytes
        .strip_prefix(MAGIC)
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
                if let Ok((saved, _)) = decode(&bytes)
                    && let Ok(cards) = saved.setup.cards()
                {
                    entry.preview = Some(Preview::new(saved, cards));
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

pub(super) fn save(saved: Saved, solved: &Solved) -> Result<(), String> {
    if !store::valid_name(&saved.name) {
        return Err("Enter a name of up to 64 characters.".into());
    }
    saved.setup.check_size()?;
    let json = serde_json::to_vec(&saved).map_err(|_| INVALID)?;
    if json.len() > HEADER {
        return Err("The solution setup exceeds 2 MiB. Shorten the input text.".into());
    }
    let snapshot = saved.setup.snapshot(solved)?;
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut body = stamp.to_le_bytes().to_vec();
    body.extend((json.len() as u32).to_le_bytes());
    body.extend(json);
    body.extend(snapshot);
    let dir = folder(true)?;
    let _lock = lock(&dir)?;
    let entries = scan(&dir);
    let name = saved.name.to_lowercase();
    if entries
        .iter()
        .filter_map(|e| e.preview.as_ref())
        .any(|p| p.name.to_lowercase() == name)
    {
        return Err("That solution name is taken. Choose another name.".into());
    }
    let slot = (1..=SLOTS)
        .find(|i| !entries.iter().any(|e| e.slot == *i))
        .ok_or("Saved solutions are full. Delete a solution first.")?;
    let temp = dir.join(format!(".{stamp}.tmp"));
    let mut file = store::private_file()
        .create_new(true)
        .open(&temp)
        .map_err(|_| ACCESS)?;
    // Link a complete file without ever replacing an occupied slot.
    let result = file
        .write_all(MAGIC)
        .and_then(|()| file.write_all(&checksum(&body).to_le_bytes()))
        .and_then(|()| file.write_all(&body))
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::hard_link(&temp, path(&dir, slot)));
    let _ = fs::remove_file(temp);
    result.map_err(|_| ACCESS.into())
}
