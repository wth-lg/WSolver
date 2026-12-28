//! Local betting rules. Serialize writers on the private folder and replace only
//! the complete archive the user saw.
use super::*;
use crate::desktop::model::menus::Menus;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

pub const CAPACITY: usize = 16;
pub const NAME_LIMIT: usize = 24;
const FILE: &str = "plans.json";
const LIMIT: u64 = 128 * 1024;
const ACCESS: &str = "Check private access to the Betting plans folder on this Mac.";
const CHANGED: &str = "Saved plans changed. Reopen Betting plans and choose again.";
const INVALID: &str = "The saved betting plans are damaged or incompatible. No changes made.";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    id: u64,
    pub name: String,
    pub menus: Menus,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    version: u32,
    revision: u64,
    entries: Vec<Plan>,
}

impl Plan {
    pub fn check(&self) -> Result<(), String> {
        if Book::load()?.entries.contains(self) {
            Ok(())
        } else {
            Err(CHANGED.into())
        }
    }
}

impl Book {
    pub fn entries(&self) -> &[Plan] {
        &self.entries
    }

    pub fn load() -> Result<Self, String> {
        Self::read(folder(false)?.as_deref())
    }

    fn read(dir: Option<&Path>) -> Result<Self, String> {
        let empty = Self {
            version: 1,
            revision: 0,
            entries: vec![],
        };
        let Some(dir) = dir else { return Ok(empty) };
        let path = dir.join(FILE);
        let meta = match path.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(empty),
            Ok(m) if m.is_file() && m.len() <= LIMIT => m,
            _ => return Err(ACCESS.into()),
        };
        let mut file = open(&path)?;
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
        let book: Self = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        if book.version != 1 {
            return Err("This version of WSolver cannot open these betting plans.".into());
        }
        if book.revision == 0 || book.entries.len() > CAPACITY {
            return Err(INVALID.into());
        }
        let mut names = HashSet::new();
        let mut last = book.revision;
        for plan in &book.entries {
            if plan.id == 0
                || plan.id > last
                || !name_ok(&plan.name)
                || !names.insert(plan.name.to_lowercase())
                || plan.menus.plan_rules().is_err()
            {
                return Err(INVALID.into());
            }
            last = plan.id - 1;
        }
        Ok(book)
    }

    pub fn save(&mut self, name: &str, menus: &Menus) -> Result<(), String> {
        if !name_ok(name) {
            return Err(format!(
                "Enter a name of up to {NAME_LIMIT} characters without extra spaces at the ends."
            ));
        }
        if self
            .entries
            .iter()
            .any(|p| p.name.to_lowercase() == name.to_lowercase())
        {
            return Err("That name is taken. Choose another name.".into());
        }
        if self.entries.len() >= CAPACITY {
            return Err("Delete a plan to make room for another.".into());
        }
        menus.plan_rules()?;
        self.update(|next| {
            next.entries.insert(
                0,
                Plan {
                    id: next.revision,
                    name: name.into(),
                    menus: menus.clone(),
                },
            )
        })
    }

    pub fn delete(&mut self, plan: &Plan) -> Result<(), String> {
        let i = self.entries.iter().position(|p| p == plan).ok_or(CHANGED)?;
        self.update(|next| {
            next.entries.remove(i);
        })
    }

    fn update(&mut self, edit: impl FnOnce(&mut Self)) -> Result<(), String> {
        let mut next = self.clone();
        next.revision = next.revision.checked_add(1).ok_or(INVALID)?;
        edit(&mut next);
        let data = serde_json::to_vec(&next).map_err(|_| INVALID)?;
        if data.len() as u64 > LIMIT {
            return Err("These plans exceed 128 KiB. Shorten the size lists.".into());
        }
        let dir = folder(true)?.ok_or(ACCESS)?;
        let lock = open(&dir)?;
        lock.try_lock()
            .map_err(|_| "Betting plans are busy. Try again in a moment.")?;
        if Self::read(Some(&dir))? != *self {
            return Err(CHANGED.into());
        }
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp = dir.join(format!(".plans-{stamp}.tmp"));
        let mut options = private_file();
        #[cfg(target_os = "macos")]
        options.custom_flags(libc::O_NOFOLLOW_ANY);
        let mut stage = options.create_new(true).open(&tmp).map_err(|_| ACCESS)?;
        if stage
            .write_all(&data)
            .and_then(|()| stage.sync_all())
            .and_then(|()| fs::rename(&tmp, dir.join(FILE)))
            .is_err()
        {
            let _ = fs::remove_file(tmp);
            return Err("Could not save betting plans. Check access and free space.".into());
        }
        *self = next;
        Ok(())
    }
}

fn name_ok(name: &str) -> bool {
    valid_name(name) && name.chars().count() <= NAME_LIMIT
}

fn open(path: &Path) -> Result<File, String> {
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "macos")]
    opts.custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK);
    #[cfg(target_os = "linux")]
    opts.custom_flags(0x20000 | 0x800); // O_NOFOLLOW | O_NONBLOCK
    opts.open(path).map_err(|_| ACCESS.into())
}

fn folder(create: bool) -> Result<Option<PathBuf>, String> {
    let dir = directory()?.join("Betting plans");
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
                let mut builder = DirBuilder::new();
                #[cfg(unix)]
                builder.mode(0o700);
                builder.create(path).map_err(|_| ACCESS)?;
            }
            _ => return Err(ACCESS.into()),
        }
    }
    Ok(Some(dir))
}
