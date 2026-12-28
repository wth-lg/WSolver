//! Trusted local comparisons. Read one bounded slot at a time on a worker.
//! A stamped, checked envelope binds the view and setup to the complete cache.
use super::{directory, private_file, valid_name};
use crate::desktop::model::Setup;
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};
use wsolver::reports::flops::strategy::{MAX_BOARDS, archive};

pub const CAPACITY: usize = 8;
pub const NAME_LIMIT: usize = 24;
const MAGIC: &[u8; 4] = b"WFR\x01";
const MAX_HEADER: usize = 2 << 20;
const MAX_FILE: usize = 32 + MAX_HEADER + archive::MAX_BYTES;
const ACCESS: &str = "Check access and private permissions for Flop reports on this Mac.";
const BUSY: &str = "This report is being updated. Reopen it when the update finishes.";
const CHANGED: &str = "This report changed. Refresh the list and try again.";
pub const INVALID: &str = "This report is damaged or incompatible. Choose another report.";

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Grouping {
    Boards,
    Suits,
    Pairing,
    High,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub name: String,
    /// The selected decision uses exact public keys in setup.line.
    pub setup: Setup,
    pub boards: Vec<[u8; 3]>,
    pub by: Grouping,
    pub focus: Option<usize>,
}

impl Header {
    fn valid(&self) -> bool {
        valid_name(&self.name)
            && self.name.chars().count() <= NAME_LIMIT
            && (1..=MAX_BOARDS).contains(&self.boards.len())
            && self.boards.iter().enumerate().all(|(i, &[a, b, c])| {
                a < b && b < c && c < 52 && !self.boards[..i].contains(&[a, b, c])
            })
            && self.setup.line.len() <= wsolver::navigation::MAX_DECISIONS
            && self.setup.check_size().is_ok()
    }
}

#[derive(Clone, Debug, Hash)]
pub struct Entry {
    slot: usize,
    revision: u64,
    pub name: Option<String>,
    pub count: usize,
}

fn folder(create: bool) -> Result<Option<PathBuf>, String> {
    let dir = directory().map_err(|_| ACCESS)?.join("Flop reports");
    let paths: Vec<_> = dir.ancestors().take(5).collect();
    for path in paths.into_iter().rev() {
        match path.symlink_metadata() {
            Ok(m) if m.is_dir() =>
            {
                #[cfg(unix)]
                if path == dir && m.mode() & 0o077 != 0 {
                    return Err(ACCESS.into());
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if !create {
                    return Ok(None);
                }
                let mut make = DirBuilder::new();
                #[cfg(unix)]
                make.mode(0o700);
                make.create(path).map_err(|_| ACCESS)?;
            }
            _ => return Err(ACCESS.into()),
        }
    }
    Ok(Some(dir))
}

fn options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "macos")]
    options.custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK);
    #[cfg(target_os = "linux")]
    options.custom_flags(0x20000 | 0x800); // O_NOFOLLOW | O_NONBLOCK
    options
}

fn lock(dir: &Path) -> Result<File, String> {
    let file = options().open(dir).map_err(|_| ACCESS)?;
    file.try_lock()
        .map_err(|_| "Saved reports are busy. Try again in a moment.")?;
    Ok(file)
}

fn path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("report-{slot:02}.wfr"))
}

fn read(path: &Path) -> Result<Option<(File, Vec<u8>)>, String> {
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= MAX_FILE as u64 => m,
        _ => return Err(ACCESS.into()),
    };
    let mut file = options().open(path).map_err(|_| ACCESS)?;
    let opened = file.metadata().map_err(|_| ACCESS)?;
    #[cfg(unix)]
    if opened.nlink() != 1
        || opened.mode() & 0o077 != 0
        || opened.ino() != meta.ino()
        || opened.dev() != meta.dev()
    {
        return Err(ACCESS.into());
    }
    if !opened.is_file() || opened.len() != meta.len() {
        return Err(CHANGED.into());
    }
    let mut bytes = vec![0; meta.len() as usize];
    file.read_exact(&mut bytes).map_err(|_| CHANGED)?;
    if file.read(&mut [0]).map_err(|_| ACCESS)? != 0 {
        return Err(CHANGED.into());
    }
    Ok(Some((file, bytes)))
}

fn checksum(a: &[u8], b: &[u8]) -> u64 {
    a.iter().chain(b).fold(0xcbf29ce484222325, |sum, &byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

fn decode(bytes: &[u8]) -> Option<(Header, usize)> {
    let body = bytes.strip_prefix(MAGIC)?;
    let (sum, payload) = body.split_first_chunk()?;
    if checksum(payload, &[]) != u64::from_le_bytes(*sum) {
        return None;
    }
    let (len, rest) = payload.get(16..)?.split_first_chunk()?;
    let n = u32::from_le_bytes(*len) as usize;
    if n > MAX_HEADER {
        return None;
    }
    let (json, cache) = rest.split_at_checked(n)?;
    if cache.is_empty() || cache.len() > archive::MAX_BYTES {
        return None;
    }
    let header: Header = serde_json::from_slice(json).ok()?;
    header
        .valid()
        .then_some((header, bytes.len() - cache.len()))
}

fn scan(dir: &Path, cancel: &AtomicBool) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for slot in 1..=CAPACITY {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        if let Some((_, bytes)) = read(&path(dir, slot))? {
            let (name, count) = decode(&bytes)
                .map(|(h, _)| (Some(h.name), h.boards.len()))
                .unwrap_or_default();
            entries.push(Entry {
                slot,
                revision: checksum(&bytes, &[]),
                name,
                count,
            });
        }
    }
    Ok(entries)
}

pub fn list(cancel: &AtomicBool) -> Result<Vec<Entry>, String> {
    let Some(dir) = folder(false)? else {
        return Ok(Vec::new());
    };
    let _lock = lock(&dir)?;
    scan(&dir, cancel)
}

fn current(dir: &Path, entry: &Entry) -> Result<(File, Vec<u8>), String> {
    let (file, bytes) = read(&path(dir, entry.slot))?.ok_or(CHANGED)?;
    if checksum(&bytes, &[]) != entry.revision {
        return Err(CHANGED.into());
    }
    Ok((file, bytes))
}

pub fn open(entry: &Entry) -> Result<(Header, Vec<u8>), String> {
    let dir = folder(false)?.ok_or(CHANGED)?;
    let _lock = lock(&dir)?;
    let (_, mut bytes) = current(&dir, entry)?;
    let (header, offset) = decode(&bytes).ok_or(INVALID)?;
    bytes.drain(..offset);
    Ok((header, bytes))
}

pub fn remove(entry: &Entry) -> Result<(), String> {
    let dir = folder(false)?.ok_or(CHANGED)?;
    let _lock = lock(&dir)?;
    let (file, _) = current(&dir, entry)?;
    file.try_lock().map_err(|_| BUSY)?;
    fs::remove_file(path(&dir, entry.slot)).map_err(|_| ACCESS.into())
}

fn encode(header: &Header, cache: &[u8]) -> Result<Vec<u8>, String> {
    if !header.valid() || cache.is_empty() || cache.len() > archive::MAX_BYTES {
        return Err(INVALID.into());
    }
    let json = serde_json::to_vec(header).map_err(|_| INVALID)?;
    if json.len() > MAX_HEADER {
        return Err("Shorten the report setup to fit in 2 MiB.".into());
    }
    Ok(json)
}

pub fn save(header: &Header, cache: &[u8]) -> Result<(), String> {
    let json = encode(header, cache)?;
    let dir = folder(true)?.ok_or(ACCESS)?;
    let lock = lock(&dir)?;
    let entries = scan(&dir, &false.into())?;
    let key = header.name.to_lowercase();
    for item in &entries {
        let name = item
            .name
            .as_ref()
            .ok_or("Remove damaged reports before saving a new one.")?;
        if name.to_lowercase() == key {
            return Err("That name is taken. Choose another name.".into());
        }
    }
    let slot = (1..=CAPACITY)
        .find(|i| !entries.iter().any(|e| e.slot == *i))
        .ok_or("Saved reports are full. Remove a report first.")?;
    write_report(&dir, &lock, slot, &json, cache, None).map(|_| ())
}

// Keep a lock on this slot across solves. The directory lock only covers
// opening and publishing, so unrelated slots remain usable between boards.
pub struct Writer {
    entry: Entry,
    lease: File,
    header: Header,
}

impl Writer {
    pub fn begin(entry: Entry) -> Result<(Self, Vec<u8>), String> {
        let dir = folder(false)?.ok_or(CHANGED)?;
        let _lock = lock(&dir)?;
        let (lease, mut bytes) = current(&dir, &entry)?;
        lease.try_lock().map_err(|_| BUSY)?;
        let (header, offset) = decode(&bytes).ok_or(INVALID)?;
        bytes.drain(..offset);
        Ok((
            Self {
                entry,
                lease,
                header,
            },
            bytes,
        ))
    }

    pub fn replace(
        &mut self,
        cache: &[u8],
        line: &[String],
        by: Grouping,
        focus: Option<usize>,
    ) -> Result<(), String> {
        self.header.setup.line = line.to_vec();
        self.header.by = by;
        self.header.focus = focus;
        let json = encode(&self.header, cache)?;
        let dir = folder(false)?.ok_or(CHANGED)?;
        let lock = lock(&dir)?;
        (self.lease, self.entry.revision) =
            write_report(&dir, &lock, self.entry.slot, &json, cache, Some(self))?;
        Ok(())
    }

    pub fn entry(&self) -> Entry {
        self.entry.clone()
    }
}

fn write_report(
    dir: &Path,
    lock: &File,
    slot: usize,
    json: &[u8],
    cache: &[u8],
    prior: Option<&Writer>,
) -> Result<(File, u64), String> {
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut prefix = MAGIC.to_vec();
    prefix.extend([0; 8]);
    prefix.extend(stamp.to_le_bytes());
    prefix.extend((json.len() as u32).to_le_bytes());
    prefix.extend(json);
    let sum = checksum(&prefix[12..], cache);
    prefix[4..12].copy_from_slice(&sum.to_le_bytes());
    let temp = dir.join(format!(".{}-{stamp}.tmp", std::process::id()));
    let mut opts = private_file();
    #[cfg(target_os = "macos")]
    opts.custom_flags(libc::O_NOFOLLOW_ANY);
    let mut file = opts.create_new(true).open(&temp).map_err(|_| ACCESS)?;
    let dest = path(dir, slot);
    let failed = "Could not save this report. Check free space and permissions.";
    let result = (|| -> Result<(), String> {
        // Transfer the slot lock without leaving the replacement unprotected.
        if prior.is_some() {
            file.try_lock().map_err(|_| BUSY)?;
        }
        file.write_all(&prefix)
            .and_then(|()| file.write_all(cache))
            .and_then(|()| file.sync_all())
            .map_err(|_| failed)?;
        if let Some(writer) = prior {
            let (file, _) = current(dir, &writer.entry)?;
            // An identical copy has the same revision but a different lock.
            #[cfg(unix)]
            {
                let now = file.metadata().map_err(|_| ACCESS)?;
                let held = writer.lease.metadata().map_err(|_| ACCESS)?;
                if (now.dev(), now.ino()) != (held.dev(), held.ino()) {
                    return Err(CHANGED.into());
                }
            }
        }
        publish(lock, &temp, &dest, prior.is_some()).map_err(|_| failed.into())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    Ok((file, checksum(&prefix, cache)))
}

#[cfg(target_os = "macos")]
fn publish(dir: &File, temp: &Path, dest: &Path, replace: bool) -> std::io::Result<()> {
    use std::{
        ffi::CString,
        os::{fd::AsRawFd, unix::ffi::OsStrExt},
    };
    let name = |p: &Path| CString::new(p.file_name().unwrap().as_bytes());
    let from = name(temp)?;
    let to = name(dest)?;
    let fd = dir.as_raw_fd();
    let flags = if replace { 0 } else { libc::RENAME_EXCL };
    // SAFETY: the locked directory and both generated single-component names
    // live through the call. RENAME_EXCL refuses an occupied slot.
    if unsafe { libc::renameatx_np(fd, from.as_ptr(), fd, to.as_ptr(), flags) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn publish(_dir: &File, temp: &Path, dest: &Path, replace: bool) -> std::io::Result<()> {
    if replace {
        return fs::rename(temp, dest);
    }
    fs::hard_link(temp, dest)?;
    fs::remove_file(temp)
}
