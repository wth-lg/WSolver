//! Small cash-game library. Indices refer to the exact revision a player saw.
use super::{draft::Draft, recipe::Recipe};
use crate::desktop::store::{private::ArchiveFile, valid_name};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(super) const CAPACITY: usize = 32;
pub(super) const NAME: usize = 30;
pub(super) const TAG: usize = 18;
const INVALID: &str = "Check the Omaha setups file. It may be damaged or from a newer version.";
const FILE: ArchiveFile = ArchiveFile {
    folder: "Omaha setups",
    name: "setups.json",
    limit: 512 * 1024,
    changed: "Omaha setups changed on disk. Reload before choosing again.",
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub name: String,
    pub tag: String,
    pub recipe: Recipe,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Book {
    version: u32,
    revision: u64,
    entries: Vec<Entry>,
}

fn label_ok(text: &str, limit: usize) -> bool {
    valid_name(text) && text.chars().count() <= limit && !text.contains(['\u{2028}', '\u{2029}'])
}

fn labels(name: &str, tag: &str) -> Result<(), String> {
    if !label_ok(name, NAME) {
        return Err(format!("Choose a name with 1 to {NAME} characters."));
    }
    if !tag.is_empty() && !label_ok(tag, TAG) {
        return Err(format!(
            "Use one tag up to {TAG} characters or leave it blank."
        ));
    }
    Ok(())
}

const MAX_COPY: usize = 32 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transfer {
    format: String,
    setup: Entry,
}

impl Entry {
    fn format(&self) -> &'static str {
        if self.recipe.has_lists() {
            "wsolver-omaha-setup-v2"
        } else {
            "wsolver-omaha-setup-v1"
        }
    }

    pub fn from_copy(text: &str) -> Result<Self, String> {
        if text.len() > MAX_COPY {
            return Err("Paste only one setup, up to 32 KiB.".into());
        }
        let copy: Transfer =
            serde_json::from_str(text).map_err(|_| "Paste one complete setup from Copy setup.")?;
        if copy.format != copy.setup.format() {
            return Err(
                "This setup format is not supported. Use a copy from this version of WSolver."
                    .into(),
            );
        }
        labels(&copy.setup.name, &copy.setup.tag)?;
        copy.setup.recipe.draft()?;
        Ok(copy.setup)
    }
}

impl Book {
    fn required_version(&self) -> u32 {
        if self.entries.iter().any(|e| e.recipe.has_lists()) {
            2
        } else {
            1
        }
    }

    pub fn export(&self, index: usize) -> Result<String, String> {
        self.open(index)?;
        let transfer = Transfer {
            format: self.entries[index].format().into(),
            setup: self.entries[index].clone(),
        };
        let copy = serde_json::to_string(&transfer).map_err(|_| INVALID)?;
        if copy.len() > MAX_COPY {
            return Err("A setup must fit in 32 KiB to copy.".into());
        }
        Ok(copy)
    }

    pub fn load() -> Result<Self, String> {
        Self::decode(FILE.read()?.as_deref())
    }

    fn decode(bytes: Option<&[u8]>) -> Result<Self, String> {
        let Some(bytes) = bytes else {
            return Ok(Self {
                version: 1,
                revision: 0,
                entries: vec![],
            });
        };
        let book: Self = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if book.version != book.required_version()
            || book.revision == 0
            || book.entries.len() > CAPACITY
        {
            return Err(INVALID.into());
        }
        let mut names = HashSet::new();
        for entry in &book.entries {
            labels(&entry.name, &entry.tag).map_err(|_| INVALID)?;
            if !names.insert(entry.name.to_lowercase()) {
                return Err(INVALID.into());
            }
            entry.recipe.draft().map_err(|_| INVALID)?;
        }
        Ok(book)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn open(&self, index: usize) -> Result<Draft, String> {
        if *self != Self::load()? {
            return Err(FILE.changed.into());
        }
        self.entries.get(index).ok_or(FILE.changed)?.recipe.draft()
    }

    fn check(&self, name: &str, tag: &str, except: Option<usize>) -> Result<(), String> {
        labels(name, tag)?;
        let key = name.to_lowercase();
        if self
            .entries
            .iter()
            .enumerate()
            .any(|(i, e)| Some(i) != except && e.name.to_lowercase() == key)
        {
            return Err("That setup name is taken. Choose another name.".into());
        }
        Ok(())
    }

    pub fn save(&mut self, name: &str, tag: &str, draft: &Draft) -> Result<(), String> {
        self.check(name, tag, None)?;
        if self.entries.len() >= CAPACITY {
            return Err("Remove a setup to make room for another.".into());
        }
        let entry = Entry {
            name: name.into(),
            tag: tag.into(),
            recipe: Recipe::capture(draft)?,
        };
        self.update(|entries| entries.insert(0, entry))
    }

    pub fn rename(&mut self, index: usize, name: &str, tag: &str) -> Result<(), String> {
        self.check(name, tag, Some(index))?;
        if index >= self.entries.len() {
            return Err(FILE.changed.into());
        }
        self.update(|entries| {
            entries[index].name = name.into();
            entries[index].tag = tag.into();
        })
    }

    pub fn remove(&mut self, index: usize) -> Result<(), String> {
        if index >= self.entries.len() {
            return Err(FILE.changed.into());
        }
        self.update(|entries| {
            entries.remove(index);
        })
    }

    fn update(&mut self, edit: impl FnOnce(&mut Vec<Entry>)) -> Result<(), String> {
        let mut next = self.clone();
        next.revision = next.revision.checked_add(1).ok_or(INVALID)?;
        edit(&mut next.entries);
        next.version = next.required_version();
        let bytes = serde_json::to_vec(&next).map_err(|_| INVALID)?;
        FILE.replace(&bytes, |previous| Ok(Self::decode(previous)? == *self))?;
        *self = next;
        Ok(())
    }
}
