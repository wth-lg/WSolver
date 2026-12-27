//! Private street-start assumptions, independent of the hand history archive.
use crate::{desktop::store, history::Street};
use chop_solver::range::parse_range;
use serde::{Deserialize, Deserializer, Serialize};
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

pub(super) const LIMIT: usize = 16;
pub(super) const SIDE: usize = 16 * 1024;
const MAX_BYTES: u64 = 1024 * 1024;
const ACCESS: &str = "Check permissions and links in Application Support/WSolver/Review.";
const INVALID: &str = "Cannot read ranges.json. Check its version and contents, then reload.";
const CHANGED: &str = "Saved ranges changed on disk. Reload before continuing.";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pair {
    pub name: String,
    #[serde(deserialize_with = "street")]
    pub street: Street,
    pub oop: String,
    pub ip: String,
}

fn street<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Street, D::Error> {
    match String::deserialize(d)?.as_str() {
        "flop" => Ok(Street::Flop),
        "turn" => Ok(Street::Turn),
        "river" => Ok(Street::River),
        _ => Err(serde::de::Error::custom("unknown postflop street")),
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    version: u8,
    pairs: Vec<Pair>,
}

fn validate(rows: &[Pair]) -> Result<()> {
    if rows.len() > LIMIT {
        return Err("All 16 slots are full. Delete a pair first.");
    }
    let mut names = std::collections::HashSet::new();
    for pair in rows {
        let name = &pair.name;
        if !store::valid_name(name)
            || name.chars().count() > 24
            || name.contains(['\u{2028}', '\u{2029}'])
        {
            return Err("Use 1–24 characters with no outer spaces or line breaks.");
        }
        if !names.insert(name.to_lowercase()) {
            return Err("Name in use. Choose a different name.");
        }
        for range in [&pair.oop, &pair.ip] {
            if range.len() > SIDE
                || range.contains(char::is_control)
                || !parse_range(range, &[]).is_ok_and(|hands| !hands.is_empty())
            {
                return Err(INVALID);
            }
        }
    }
    Ok(())
}

fn folder(create: bool) -> Result<PathBuf> {
    let dir = store::directory().map_err(|_| ACCESS)?.join("Review");
    // Refuse links from HOME through the private Review directory.
    for path in dir
        .ancestors()
        .take(5)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        match path.symlink_metadata() {
            Ok(m) if m.is_dir() =>
            {
                #[cfg(unix)]
                if path == dir && m.mode() & 0o077 != 0 {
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

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= MAX_BYTES => m,
        _ => return Err(ACCESS),
    };
    let mut options = OpenOptions::new();
    #[cfg(target_os = "macos")]
    options.custom_flags(0x0100 | 0x0004); // Darwin O_NOFOLLOW | O_NONBLOCK
    let file = options.read(true).open(path).map_err(|_| ACCESS)?;
    let opened = file.metadata().map_err(|_| ACCESS)?;
    #[cfg(unix)]
    if opened.nlink() != 1
        || opened.mode() & 0o077 != 0
        || opened.ino() != meta.ino()
        || opened.dev() != meta.dev()
    {
        return Err(ACCESS);
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ACCESS)?;
    if bytes.len() as u64 != meta.len() {
        return Err(CHANGED);
    }
    Ok(Some(bytes))
}

#[derive(Default)]
pub(super) struct Library {
    pub rows: Vec<Pair>,
    original: Option<Vec<u8>>,
}

impl Library {
    pub fn load() -> Result<Self> {
        let Some(bytes) = read(&folder(false)?.join("ranges.json"))? else {
            return Ok(Self::default());
        };
        let file: Archive = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        // Typed decoding rejects duplicate keys. Also reject positional structs.
        if file.version != 1
            || validate(&file.pairs).is_err()
            || serde_json::from_slice::<serde_json::Value>(&bytes).map_err(|_| INVALID)?
                != serde_json::to_value(&file).map_err(|_| INVALID)?
        {
            return Err(INVALID);
        }
        Ok(Self {
            rows: file.pairs,
            original: Some(bytes),
        })
    }

    pub fn current(&self) -> Result<()> {
        if read(&folder(false)?.join("ranges.json"))? != self.original {
            return Err(CHANGED);
        }
        Ok(())
    }

    pub fn save(&mut self, rows: Vec<Pair>) -> Result<()> {
        validate(&rows)?;
        let archive = Archive {
            version: 1,
            pairs: rows,
        };
        let bytes = serde_json::to_vec(&archive).map_err(|_| INVALID)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(INVALID);
        }
        let dir = folder(true)?;
        let lock = File::open(&dir).map_err(|_| ACCESS)?;
        lock.try_lock()
            .map_err(|_| "Saved ranges are busy. Try again.")?;
        self.current()?;
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp = dir.join(format!(".ranges-{stamp}.tmp"));
        let mut stage = store::private_file()
            .create_new(true)
            .open(&tmp)
            .map_err(|_| ACCESS)?;
        if stage
            .write_all(&bytes)
            .and_then(|()| stage.sync_all())
            .and_then(|()| fs::rename(&tmp, dir.join("ranges.json")))
            .is_err()
        {
            let _ = fs::remove_file(tmp);
            return Err("Could not save ranges. Check free space and folder permissions.");
        }
        self.rows = archive.pairs;
        self.original = Some(bytes);
        Ok(())
    }
}
