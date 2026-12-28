//! Readers see a single rename. Serialize compare-and-replace on the
//! private directory, which stays locked across replacement of the file.
use super::super::{directory, private_file};
use super::{CAPACITY, Drill, Error, QUESTIONS};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

const FILE: &str = "sets.wps";
// Up to 128 UTF-8 name bytes and 40 columns per set, plus framing.
const MAX: usize = 32 + CAPACITY * (256 + QUESTIONS * (Drill::MAX_BYTES + 2));

pub(super) fn check(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn folder(create: bool) -> Result<Option<PathBuf>, Error> {
    let dir = directory()
        .map_err(|_| Error::Access)?
        .join("Personal drills");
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
                    return Err(Error::Access);
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if !create {
                    return Ok(None);
                }
                let mut builder = DirBuilder::new();
                #[cfg(unix)]
                builder.mode(0o700);
                builder.create(path).map_err(|_| Error::Access)?;
            }
            _ => return Err(Error::Access),
        }
    }
    Ok(Some(dir))
}

fn open(path: &Path) -> Result<File, Error> {
    let mut options = OpenOptions::new();
    #[cfg(target_os = "macos")]
    options.custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK);
    #[cfg(target_os = "linux")]
    options.custom_flags(0x20000 | 0x800); // O_NOFOLLOW | O_NONBLOCK
    options.read(true).open(path).map_err(|_| Error::Access)
}

pub(super) fn read() -> Result<Option<Vec<u8>>, Error> {
    let Some(dir) = folder(false)? else {
        return Ok(None);
    };
    let path = dir.join(FILE);
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= MAX as u64 => m,
        _ => return Err(Error::Access),
    };
    let mut f = open(&path)?;
    let opened = f.metadata().map_err(|_| Error::Access)?;
    #[cfg(unix)]
    if opened.nlink() != 1
        || opened.mode() & 0o077 != 0
        || opened.ino() != meta.ino()
        || opened.dev() != meta.dev()
    {
        return Err(Error::Access);
    }
    if !opened.is_file() || opened.len() != meta.len() {
        return Err(Error::Stale);
    }
    let mut bytes = vec![0; meta.len() as usize];
    f.read_exact(&mut bytes).map_err(|_| Error::Stale)?;
    if f.read(&mut [0]).map_err(|_| Error::Access)? != 0 {
        return Err(Error::Stale);
    }
    Ok(Some(bytes))
}

pub(super) fn stamp() -> Result<u64, Error> {
    let elapsed = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|_| Error::Access)?;
    u64::try_from(elapsed.as_nanos())
        .ok()
        .filter(|&n| n > 0)
        .ok_or(Error::Access)
}

pub(super) fn save(before: Option<&[u8]>, bytes: &[u8], cancel: &AtomicBool) -> Result<(), Error> {
    check(cancel)?;
    if bytes.len() > MAX {
        return Err(Error::Invalid);
    }
    let dir = folder(true)?.ok_or(Error::Access)?;
    let lock = open(&dir)?;
    lock.try_lock().map_err(|_| Error::Busy)?;
    if read()?.as_deref() != before {
        return Err(Error::Stale);
    }
    let stamp = stamp()?;
    let tmp = dir.join(format!(".sets-{stamp}.tmp"));
    let mut options = private_file();
    #[cfg(target_os = "macos")]
    options.custom_flags(libc::O_NOFOLLOW_ANY);
    let mut stage = options
        .create_new(true)
        .open(&tmp)
        .map_err(|_| Error::Access)?;
    let result = stage
        .write_all(bytes)
        .and_then(|()| stage.sync_all())
        .map_err(|_| Error::Access)
        .and_then(|()| check(cancel))
        .and_then(|()| fs::rename(&tmp, dir.join(FILE)).map_err(|_| Error::Access));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
