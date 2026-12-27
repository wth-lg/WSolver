//! Private fixed slots. A reader sees a complete file or no file.
use super::data::{INVALID, Snapshot};
use crate::desktop::store;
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

pub(super) const SLOTS: usize = 8;
const MAX_BYTES: usize = 4 << 20;
const MAGIC: &[u8; 4] = b"WSR\x01";
const ACCESS: &str = "Check access to the WSolver Review folder and its private files.";
const CHANGED: &str = "This copy changed. Refresh the list before trying again.";
type Result<T> = std::result::Result<T, &'static str>;

pub(super) struct Entry {
    pub slot: usize,
    pub preview: Option<(String, usize)>,
    revision: Option<u64>,
}

fn folder(create: bool) -> Result<PathBuf> {
    let dir = store::directory().map_err(|_| ACCESS)?.join("Review");
    // Refuse redirected folders from HOME through the private Review directory.
    let paths: Vec<_> = dir.ancestors().take(5).collect();
    for path in paths.into_iter().rev() {
        match path.symlink_metadata() {
            Ok(meta) if meta.is_dir() =>
            {
                #[cfg(unix)]
                if path == dir && meta.mode() & 0o077 != 0 {
                    return Err(ACCESS);
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if !create {
                    break;
                }
                let mut builder = DirBuilder::new();
                #[cfg(unix)]
                builder.mode(0o700);
                builder.create(path).map_err(|_| ACCESS)?;
            }
            _ => return Err(ACCESS),
        }
    }
    Ok(dir)
}

fn path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("review-{slot:02}.wsr"))
}

fn lock(dir: &Path) -> Result<File> {
    let file = File::open(dir).map_err(|_| ACCESS)?;
    file.try_lock()
        .map_err(|_| "Saved copies are busy. Please try again.")?;
    Ok(file)
}

// Detect accidental changes, including a different creation stamp for a reused slot.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |sum, b| {
        (sum ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= MAX_BYTES as u64 => m,
        _ => return Err(ACCESS),
    };
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "macos")]
    options.custom_flags(0x0100 | 0x0004); // O_NOFOLLOW | O_NONBLOCK on Darwin
    let file = options.open(path).map_err(|_| ACCESS)?;
    let opened = file.metadata().map_err(|_| ACCESS)?;
    #[cfg(unix)]
    if opened.nlink() != 1
        || opened.mode() & 0o077 != 0
        || opened.ino() != meta.ino()
        || opened.dev() != meta.dev()
    {
        return Err(ACCESS);
    }
    if !opened.is_file() {
        return Err(ACCESS);
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ACCESS)?;
    if bytes.len() != meta.len() as usize {
        return Err(CHANGED);
    }
    Ok(Some(bytes))
}

fn decode(bytes: &[u8]) -> Option<Snapshot> {
    let (sum, body) = bytes.strip_prefix(MAGIC)?.split_first_chunk()?;
    if u64::from_le_bytes(*sum) != checksum(body) {
        return None;
    }
    Snapshot::decode(body.get(16..)?)
}

fn scan(dir: &Path) -> Vec<Entry> {
    let mut entries = vec![];
    for slot in 1..=SLOTS {
        let (preview, revision) = match read(&path(dir, slot)) {
            Ok(None) => continue,
            Ok(Some(bytes)) => (
                decode(&bytes).map(|s| (s.name, s.count)),
                Some(checksum(&bytes)),
            ),
            Err(_) => (None, None),
        };
        entries.push(Entry {
            slot,
            preview,
            revision,
        });
    }
    entries
}

pub(super) fn list() -> Result<Vec<Entry>> {
    Ok(scan(&folder(false)?))
}

impl Entry {
    pub fn can_remove(&self) -> bool {
        self.revision.is_some()
    }

    fn current(&self, dir: &Path) -> Result<Vec<u8>> {
        let bytes = read(&path(dir, self.slot))?.ok_or(CHANGED)?;
        if self.revision != Some(checksum(&bytes)) {
            return Err(CHANGED);
        }
        Ok(bytes)
    }

    pub fn open(&self) -> Result<Snapshot> {
        let dir = folder(false)?;
        let _lock = lock(&dir)?;
        decode(&self.current(&dir)?).ok_or(INVALID)
    }

    pub fn remove(&self) -> Result<Vec<Entry>> {
        let dir = folder(false)?;
        let _lock = lock(&dir)?;
        self.current(&dir)?;
        fs::remove_file(path(&dir, self.slot)).map_err(|_| ACCESS)?;
        Ok(scan(&dir))
    }
}

pub(super) fn save(copy: Snapshot) -> Result<Vec<Entry>> {
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut body = stamp.to_le_bytes().to_vec();
    serde_json::to_writer(&mut body, &copy).map_err(|_| INVALID)?;
    if body.len() + 12 > MAX_BYTES {
        return Err("This copy exceeds the 4 MiB storage limit.");
    }
    let dir = folder(true)?;
    let _lock = lock(&dir)?;
    let mut entries = scan(&dir);
    let name = copy.name.to_lowercase();
    if entries
        .iter()
        .filter_map(|e| e.preview.as_ref())
        .any(|(n, _)| n.to_lowercase() == name)
    {
        return Err("That name is taken. Choose another name.");
    }
    let slot = (1..=SLOTS)
        .find(|i| entries.iter().all(|e| e.slot != *i))
        .ok_or("All eight slots are full. Remove a copy first.")?;
    let temp = dir.join(format!(".{stamp}.tmp"));
    let mut file = store::private_file()
        .create_new(true)
        .open(&temp)
        .map_err(|_| ACCESS)?;
    let mut bytes = MAGIC.to_vec();
    bytes.extend(checksum(&body).to_le_bytes());
    bytes.extend(body);
    let result = file
        .write_all(&bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::hard_link(&temp, path(&dir, slot)));
    let _ = fs::remove_file(temp);
    result.map_err(|_| ACCESS)?;
    entries.insert(
        0,
        Entry {
            slot,
            preview: Some((copy.name, copy.count)),
            revision: Some(checksum(&bytes)),
        },
    );
    Ok(entries)
}
