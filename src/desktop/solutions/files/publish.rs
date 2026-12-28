//! Stage privately and publish a single name. Pin the destination directory
//! across creation, rename and cleanup, even if its path changes.
use super::*;
use std::{
    ffi::CString,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::ffi::OsStrExt,
    },
};

const WRITE: &str = "Could not write the solution. Check permissions and free space, or choose another local folder.";
const OCCUPIED: &str = "That file already exists. Choose a new filename. Nothing was replaced.";

pub(super) fn publish(
    destination: &Path,
    bytes: &[u8],
    source: Option<(&File, &Prepared)>,
) -> Result<(), String> {
    let dir = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(destination.parent().ok_or(WRITE)?)
        .map_err(|_| WRITE)?;
    if let Some((library, _)) = source {
        let a = dir.metadata().map_err(|_| WRITE)?;
        let b = library.metadata().map_err(|_| ACCESS)?;
        if (a.dev(), a.ino()) == (b.dev(), b.ino()) {
            return Err("Choose a folder outside Saved solutions.".into());
        }
    }
    let name = CString::new(destination.file_name().ok_or(WRITE)?.as_bytes()).map_err(|_| WRITE)?;
    let temp = CString::new(format!(".wsolver-{}-{}.tmp", std::process::id(), stamp())).unwrap();
    let fd = dir.as_raw_fd();
    // SAFETY: dir is open, temp is a live single-component C string, and
    // O_CREAT has a promoted mode argument. O_EXCL gives us a new private file.
    let raw = unsafe {
        libc::openat(
            fd,
            temp.as_ptr(),
            libc::O_CREAT | libc::O_EXCL | libc::O_WRONLY | libc::O_CLOEXEC,
            0o600 as libc::c_int,
        )
    };
    if raw < 0 {
        return Err(WRITE.into());
    }
    // SAFETY: openat returned a new owned descriptor. Transfer it exactly once.
    let mut file = unsafe { File::from_raw_fd(raw) };
    let result = (|| {
        let meta = file.metadata().map_err(|_| WRITE)?;
        if meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
            return Err("Choose a local folder that supports private files.".into());
        }
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|_| WRITE)?;
        if let Some((_, selected)) = source {
            selected.check()?;
        }
        // SAFETY: dir and both C strings live through the call. RENAME_EXCL
        // refuses every occupied name, including a dangling symlink.
        if unsafe { libc::renameatx_np(fd, temp.as_ptr(), fd, name.as_ptr(), libc::RENAME_EXCL) }
            != 0
        {
            return Err(
                if std::io::Error::last_os_error().kind() == ErrorKind::AlreadyExists {
                    OCCUPIED
                } else {
                    WRITE
                }
                .into(),
            );
        }
        Ok(())
    })();
    if result.is_err() {
        // SAFETY: the staging name belongs to this call in the still-open dir.
        unsafe { libc::unlinkat(fd, temp.as_ptr(), 0) };
        return result;
    }
    dir.sync_all().map_err(|_| "The file was written but its folder could not be synced. Check the folder before trying again.".into())
}
