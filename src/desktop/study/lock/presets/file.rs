//! Two fixed private slots. Only publish a complete new file into an empty slot.
use super::{INVALID, Recipe};
use crate::desktop::store::{directory, private_file};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

pub(super) const MAX: usize = 256 * 1024;
const ACCESS: &str = "Check private access to the local rules folder.";
const CHANGED: &str = "This slot changed. Go back and refresh the saved rules.";
const MAGIC: &[u8] = b"WSR1";

#[derive(Clone, Copy)]
pub(super) enum Slot {
    A,
    B,
}

fn folder(create: bool) -> Result<Option<PathBuf>, String> {
    let dir = directory()?.join("River rules");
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
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "macos")]
    opts.custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK);
    #[cfg(target_os = "linux")]
    opts.custom_flags(0x20000 | 0x800); // O_NOFOLLOW | O_NONBLOCK
    opts
}

// Detect accidental damage. The checksum never replaces validation against Study.
fn checksum(bytes: &[u8]) -> [u8; 8] {
    bytes
        .iter()
        .fold(0xcbf29ce484222325u64, |sum, &b| {
            (sum ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
        .to_le_bytes()
}

pub(super) fn decode(bytes: &[u8]) -> Result<Recipe, String> {
    let (sum, body) = bytes
        .strip_prefix(MAGIC)
        .and_then(|b| b.split_at_checked(8))
        .ok_or(INVALID)?;
    if checksum(body) != sum {
        return Err(INVALID.into());
    }
    serde_json::from_slice(body).map_err(|_| INVALID.into())
}

impl Slot {
    fn path(self, dir: &Path) -> PathBuf {
        dir.join(match self {
            Self::A => "A.wsr",
            Self::B => "B.wsr",
        })
    }

    pub(super) fn read(self) -> Result<Option<Vec<u8>>, String> {
        let Some(dir) = folder(false)? else {
            return Ok(None);
        };
        let path = self.path(&dir);
        let meta = match path.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Ok(m) if m.is_file() && m.len() <= MAX as u64 => m,
            _ => return Err(ACCESS.into()),
        };
        let mut f = options().open(path).map_err(|_| ACCESS)?;
        let opened = f.metadata().map_err(|_| ACCESS)?;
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
        f.read_exact(&mut bytes).map_err(|_| CHANGED)?;
        if f.read(&mut [0]).map_err(|_| ACCESS)? != 0 {
            return Err(CHANGED.into());
        }
        Ok(Some(bytes))
    }

    pub(super) fn check(self, expected: &[u8]) -> Result<(), String> {
        if self.read()?.as_deref() != Some(expected) {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    pub(super) fn remove(self, expected: &[u8]) -> Result<(), String> {
        let dir = folder(false)?.ok_or(CHANGED)?;
        let lock = options().open(&dir).map_err(|_| ACCESS)?;
        lock.try_lock().map_err(|_| CHANGED)?;
        self.check(expected)?;
        fs::remove_file(self.path(&dir)).map_err(|_| ACCESS.into())
    }

    pub(super) fn save(self, recipe: &Recipe) -> Result<(), String> {
        let body = serde_json::to_vec(recipe).map_err(|_| INVALID)?;
        if body.len() + 12 > MAX {
            return Err("Rules exceed 256 KiB. Shorten the ranges.".into());
        }
        let dir = folder(true)?.ok_or(ACCESS)?;
        let lock = options().open(&dir).map_err(|_| ACCESS)?;
        lock.try_lock().map_err(|_| CHANGED)?;
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp = dir.join(format!(".rules-{stamp}.tmp"));
        let mut f = private_file()
            .create_new(true)
            .open(&temp)
            .map_err(|_| ACCESS)?;
        let result = (|| {
            f.write_all(MAGIC)?;
            f.write_all(&checksum(&body))?;
            f.write_all(&body)?;
            f.sync_all()?;
            fs::hard_link(&temp, self.path(&dir))
        })();
        let _ = fs::remove_file(temp);
        result.map_err(|e| {
            if e.kind() == ErrorKind::AlreadyExists {
                CHANGED
            } else {
                ACCESS
            }
            .into()
        })
    }
}
