//! Read once when configuring a drill. Compare the original bytes under a
//! directory lock so another window's changes survive an update or deletion.
use super::Focus;
use crate::desktop::store;
use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

pub(super) const LIMIT: usize = 16;
pub(super) const NAME: usize = 32;
const MAX_BYTES: u64 = 16 * 1024;
const ACCESS: &str = "Check access to the WSolver folder in Application Support, then reload.";
const INVALID: &str = "Can’t read drills.json. Check its version and contents, then reload.";
const CHANGED: &str = "Presets changed on disk. Open Saved presets and choose Reload.";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preset {
    pub name: String,
    pub focus: Focus,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    version: u8,
    presets: Vec<Preset>,
}

fn validate(rows: &[Preset]) -> Result<(), &'static str> {
    if rows.len() > LIMIT {
        return Err("All 16 slots are full. Delete a preset or update an existing one.");
    }
    let mut names = std::collections::HashSet::new();
    for preset in rows {
        let name = &preset.name;
        if !store::valid_name(name)
            || name.chars().count() > NAME
            || name.chars().any(|c| c.is_whitespace() && c != ' ')
        {
            return Err("Use 1–32 characters with no outer spaces or line breaks.");
        }
        if !names.insert(name.to_lowercase()) {
            return Err("Name in use. Choose another or load that preset to update it.");
        }
        let f = preset.focus;
        if !matches!(f.size, 5 | 10 | 20) || f.seat.is_some_and(|s| s > 1) {
            return Err(INVALID);
        }
    }
    Ok(())
}

fn folder(create: bool) -> Result<PathBuf, &'static str> {
    let dir = store::directory().map_err(|_| ACCESS)?;
    match dir.symlink_metadata() {
        Ok(m) if m.is_dir() => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {
            if create {
                let mut builder = DirBuilder::new();
                #[cfg(unix)]
                builder.mode(0o700);
                builder.recursive(true).create(&dir).map_err(|_| ACCESS)?;
            }
        }
        _ => return Err(ACCESS),
    }
    Ok(dir)
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, &'static str> {
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= MAX_BYTES => m,
        _ => return Err(INVALID),
    };
    #[cfg(unix)]
    if meta.nlink() != 1 {
        return Err(INVALID);
    }
    let mut options = OpenOptions::new();
    #[cfg(target_os = "macos")]
    options.custom_flags(0x0100 | 0x0004); // O_NOFOLLOW | O_NONBLOCK on Darwin
    let file = options.read(true).open(path).map_err(|_| ACCESS)?;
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
    pub rows: Vec<Preset>,
    original: Option<Vec<u8>>,
}

impl Library {
    pub fn load() -> Result<Self, &'static str> {
        let Some(bytes) = read(&folder(false)?.join("drills.json"))? else {
            return Ok(Self::default());
        };
        let file: Archive = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        // Serde also accepts positional structs and omitted Option fields.
        // Require the complete named shape, retaining the actual bytes for CAS.
        if file.version != 1
            || validate(&file.presets).is_err()
            || serde_json::from_slice::<serde_json::Value>(&bytes).map_err(|_| INVALID)?
                != serde_json::to_value(&file).map_err(|_| INVALID)?
        {
            return Err(INVALID);
        }
        Ok(Self {
            rows: file.presets,
            original: Some(bytes),
        })
    }

    pub fn save(&mut self, rows: Vec<Preset>) -> Result<(), &'static str> {
        validate(&rows)?;
        let file = Archive {
            version: 1,
            presets: rows,
        };
        let bytes = serde_json::to_vec(&file).map_err(|_| INVALID)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(INVALID);
        }
        let dir = folder(true)?;
        let lock = File::open(&dir).map_err(|_| ACCESS)?;
        lock.try_lock()
            .map_err(|_| "Presets are busy. Try again in a moment.")?;
        let path = dir.join("drills.json");
        if read(&path)? != self.original {
            return Err(CHANGED);
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp = dir.join(format!(".drills-{stamp}.tmp"));
        let mut stage = store::private_file()
            .create_new(true)
            .open(&tmp)
            .map_err(|_| ACCESS)?;
        if stage
            .write_all(&bytes)
            .and_then(|()| stage.sync_all())
            .and_then(|()| fs::rename(&tmp, path))
            .is_err()
        {
            let _ = fs::remove_file(tmp);
            return Err(ACCESS);
        }
        self.rows = file.presets;
        self.original = Some(bytes);
        Ok(())
    }
}
