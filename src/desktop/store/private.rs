//! Fixed private files for named settings. A writer locks the directory
//! across the revision check and rename. Readers never create folders.
use super::{directory, private_file};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

pub struct ArchiveFile {
    pub folder: &'static str,
    pub name: &'static str,
    pub limit: u64,
    pub changed: &'static str,
}

impl ArchiveFile {
    fn access(&self) -> String {
        format!(
            "Check private access to the {} folder on this Mac.",
            self.folder
        )
    }

    pub fn read(&self) -> Result<Option<Vec<u8>>, String> {
        let Some(dir) = self.folder(false)? else {
            return Ok(None);
        };
        self.read_in(&dir)
    }

    fn read_in(&self, dir: &Path) -> Result<Option<Vec<u8>>, String> {
        let path = dir.join(self.name);
        let meta = match path.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Ok(m) if m.is_file() && m.len() <= self.limit => m,
            _ => return Err(self.access()),
        };
        let mut file = self.open(&path)?;
        let opened = file.metadata().map_err(|_| self.access())?;
        #[cfg(unix)]
        if opened.nlink() != 1
            || opened.mode() & 0o077 != 0
            || opened.ino() != meta.ino()
            || opened.dev() != meta.dev()
        {
            return Err(self.access());
        }
        if !opened.is_file() || opened.len() != meta.len() {
            return Err(self.changed.into());
        }
        let mut bytes = vec![0; meta.len() as usize];
        file.read_exact(&mut bytes).map_err(|_| self.changed)?;
        if file.read(&mut [0]).map_err(|_| self.access())? != 0 {
            return Err(self.changed.into());
        }

        Ok(Some(bytes))
    }

    pub fn replace(
        &self,
        data: &[u8],
        matches: impl FnOnce(Option<&[u8]>) -> Result<bool, String>,
    ) -> Result<(), String> {
        if data.len() as u64 > self.limit {
            return Err(format!("{} exceeds the file size limit.", self.name));
        }
        let dir = self.folder(true)?.ok_or_else(|| self.access())?;
        let lock = self.open(&dir)?;
        lock.try_lock()
            .map_err(|_| format!("{} are busy. Try again in a moment.", self.folder))?;
        if !matches(self.read_in(&dir)?.as_deref())? {
            return Err(self.changed.into());
        }
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp = dir.join(format!(".{}-{stamp}.tmp", self.name));
        let mut options = private_file();
        #[cfg(target_os = "macos")]
        options.custom_flags(libc::O_NOFOLLOW_ANY);
        let mut stage = options
            .create_new(true)
            .open(&tmp)
            .map_err(|_| self.access())?;
        if stage
            .write_all(data)
            .and_then(|()| stage.sync_all())
            .and_then(|()| fs::rename(&tmp, dir.join(self.name)))
            .is_err()
        {
            let _ = fs::remove_file(tmp);
            return Err(format!(
                "Could not save {}. Check access and free space.",
                self.folder.to_lowercase()
            ));
        }

        Ok(())
    }

    fn open(&self, path: &Path) -> Result<File, String> {
        let mut opts = OpenOptions::new();
        opts.read(true);
        #[cfg(target_os = "macos")]
        opts.custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK);
        #[cfg(target_os = "linux")]
        opts.custom_flags(0x20000 | 0x800); // O_NOFOLLOW | O_NONBLOCK
        opts.open(path).map_err(|_| self.access())
    }

    fn folder(&self, create: bool) -> Result<Option<PathBuf>, String> {
        let dir = directory()?.join(self.folder);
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
                        return Err(self.access());
                    }
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {
                    if !create {
                        return Ok(None);
                    }
                    let mut builder = DirBuilder::new();
                    #[cfg(unix)]
                    builder.mode(0o700);
                    builder.create(path).map_err(|_| self.access())?;
                }
                _ => return Err(self.access()),
            }
        }
        Ok(Some(dir))
    }
}
