//! Pin all file operations to the locked Mac directory, including cleanup.
use std::{
    ffi::{CStr, CString},
    fs::{File, Metadata},
    io::{self, ErrorKind},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::{Component, Path},
};

const SLOT: &CStr = c"stock.wslive";
const ACCESS: &str = "Check the checkpoint folder, links and private permissions.";
const BUSY: &str = "Checkpoint in use. Try again when the operation finishes.";
const WRITE: &str = "Could not save the checkpoint. Check free space and permissions.";
pub(super) const CHANGED: &str = "Checkpoint changed. Review the slot again.";

pub(super) struct Directory(File);

#[derive(Debug, PartialEq)]
pub(super) struct Revision {
    device: u64,
    inode: u64,
    pub bytes: u64,
    generation: u64,
    changed: (i64, i64),
    modified: (i64, i64),
}

fn private(m: &Metadata, mode: u32) -> bool {
    // SAFETY: geteuid takes no arguments.
    m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o7777 == mode
}

fn private_file(file: &File) -> Result<Metadata, String> {
    let m = file.metadata().map_err(|_| ACCESS)?;
    if !m.is_file() || !private(&m, 0o600) || m.nlink() != 1 {
        return Err(ACCESS.into());
    }
    Ok(m)
}

fn open(parent: &File, name: &CStr, flags: i32) -> io::Result<File> {
    let flags = flags | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK;
    // SAFETY: name is a live single component. Supply the promoted mode for O_CREAT.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            flags,
            0o600 as libc::c_int,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat handed us one owned descriptor.
    Ok(unsafe { File::from_raw_fd(fd) })
}

impl Directory {
    pub fn lock(path: &Path, create: bool) -> Result<Option<Self>, String> {
        if path.as_os_str().is_empty() {
            return Err(ACCESS.into());
        }
        let mut dir = File::open(if path.is_absolute() { "/" } else { "." }).map_err(|_| ACCESS)?;
        for part in path.components() {
            let part = match part {
                Component::RootDir | Component::CurDir => continue,
                Component::Normal(part) => CString::new(part.as_bytes()).map_err(|_| ACCESS)?,
                _ => return Err(ACCESS.into()),
            };
            let child = || open(&dir, &part, libc::O_RDONLY | libc::O_DIRECTORY);
            dir = match child() {
                Err(e) if e.kind() == ErrorKind::NotFound => {
                    if !create {
                        return Ok(None);
                    }
                    // SAFETY: dir stays open and part names one child.
                    if unsafe { libc::mkdirat(dir.as_raw_fd(), part.as_ptr(), 0o700) } != 0
                        && io::Error::last_os_error().kind() != ErrorKind::AlreadyExists
                    {
                        return Err(ACCESS.into());
                    }
                    child().map_err(|_| ACCESS)?
                }
                other => other.map_err(|_| ACCESS)?,
            };
        }
        if !private(&dir.metadata().map_err(|_| ACCESS)?, 0o700) {
            return Err(ACCESS.into());
        }
        dir.try_lock().map_err(|_| BUSY)?;
        Ok(Some(Self(dir)))
    }

    pub fn slot(&self) -> Result<Option<(File, Revision)>, String> {
        let file = match open(&self.0, SLOT, libc::O_RDONLY) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            result => result.map_err(|_| ACCESS)?,
        };
        let m = private_file(&file)?;
        let id = Revision {
            device: m.dev(),
            inode: m.ino(),
            bytes: m.len(),
            generation: super::envelope::generation(&file, m.len())?,
            changed: (m.ctime(), m.ctime_nsec()),
            modified: (m.mtime(), m.mtime_nsec()),
        };
        Ok(Some((file, id)))
    }

    pub fn check(&self, expected: Option<&Revision>) -> Result<(), String> {
        let current = self.slot()?;
        if current.as_ref().map(|(_, id)| id) != expected {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    pub fn stage(&self, stamp: u64) -> Result<Stage<'_>, String> {
        let name = CString::new(format!(".stock-{}-{stamp}.tmp", std::process::id())).unwrap();
        let file =
            open(&self.0, &name, libc::O_RDWR | libc::O_CREAT | libc::O_EXCL).map_err(|_| WRITE)?;
        let stage = Stage {
            dir: self,
            name,
            file,
            published: false,
        };
        private_file(&stage.file)?;
        Ok(stage)
    }

    fn unlink(&self, name: &CStr) -> io::Result<()> {
        // SAFETY: the directory and generated child name live through unlinkat.
        if unsafe { libc::unlinkat(self.0.as_raw_fd(), name.as_ptr(), 0) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn remove(&self, expected: &Revision) -> Result<(), String> {
        self.check(Some(expected))?;
        self.unlink(SLOT).map_err(|_| ACCESS)?;
        self.sync()
    }

    fn sync(&self) -> Result<(), String> {
        self.0.sync_all().map_err(|_| {
            "Checkpoint slot updated but folder sync failed. Review the slot again.".into()
        })
    }
}

pub(super) struct Stage<'a> {
    dir: &'a Directory,
    name: CString,
    pub file: File,
    published: bool,
}

impl Stage<'_> {
    fn owns_name(&self) -> bool {
        let Ok(file) = self.file.metadata() else {
            return false;
        };
        // A restrictive umask can prevent reopening even our own failed stage.
        let mut named = std::mem::MaybeUninit::uninit();
        // SAFETY: both handles are live. Only read stat after a successful call.
        unsafe {
            libc::fstatat(
                self.dir.0.as_raw_fd(),
                self.name.as_ptr(),
                named.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            ) == 0
                && named.assume_init_ref().st_ino == file.ino()
                && named.assume_init_ref().st_dev as u64 == file.dev()
        }
    }

    pub fn publish(mut self, prior: Option<&Revision>) -> Result<(), String> {
        private_file(&self.file)?;
        if !self.owns_name() {
            return Err(CHANGED.into());
        }
        self.dir.check(prior)?;
        let fd = self.dir.0.as_raw_fd();
        let flags = if prior.is_some() {
            0
        } else {
            libc::RENAME_EXCL
        };
        // SAFETY: both names are single components in this open, locked directory.
        if unsafe { libc::renameatx_np(fd, self.name.as_ptr(), fd, SLOT.as_ptr(), flags) } != 0 {
            return Err(WRITE.into());
        }
        self.published = true;
        self.dir.sync()
    }
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        if !self.published && self.owns_name() {
            let _ = self.dir.unlink(&self.name);
        }
    }
}
