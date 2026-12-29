use super::Study;
use crate::desktop::store::{private::ArchiveFile, valid_name};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wsolver::postflop::update::METHODS;

pub(super) const MAX: usize = 32;
const BAD: &str = "Check the three-way setups file. It may be damaged or from another version.";
const FILE: ArchiveFile = ArchiveFile {
    folder: "Three-way setups",
    name: "setups.json",
    limit: 2 * 1024 * 1024,
    changed: "Another window changed these setups. Reload before saving.",
};

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub name: String,
    pub study: Study,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Data {
    version: u8,
    entries: Vec<Entry>,
}

pub(super) struct Book {
    bytes: Option<Vec<u8>>,
    pub entries: Vec<Entry>,
}

impl Book {
    pub fn load() -> Result<Self, String> {
        let bytes = FILE.read()?;
        let entries = if let Some(data) = &bytes {
            let book: Data = serde_json::from_slice(data).map_err(|_| BAD)?;
            let mut names = HashSet::new();
            if book.version != 1
                || book.entries.len() > MAX
                || book.entries.iter().any(|e| {
                    !valid_name(&e.name)
                        || !names.insert(e.name.to_lowercase())
                        || !(1..=3).contains(&e.study.button)
                        || !METHODS.iter().any(|m| m.2 == e.study.method)
                })
            {
                return Err(BAD.into());
            }
            book.entries
        } else {
            vec![]
        };
        Ok(Self { bytes, entries })
    }

    pub fn insert(&mut self, name: &str, study: &Study) -> Result<(), String> {
        let name = name.trim();
        if !valid_name(name) || name.chars().count() > 32 || name.contains(['\u{2028}', '\u{2029}'])
        {
            return Err("Choose a name between 1 and 32 characters.".into());
        }
        if self.entries.len() >= MAX {
            return Err("All 32 slots are in use. Remove a setup first.".into());
        }
        let key = name.to_lowercase();
        if self.entries.iter().any(|e| e.name.to_lowercase() == key) {
            return Err("That name is taken. Choose a different name.".into());
        }
        let mut entries = self.entries.clone();
        entries.insert(
            0,
            Entry {
                name: name.into(),
                study: study.clone(),
            },
        );
        self.save(entries)
    }

    pub fn remove(&mut self, index: usize) -> Result<(), String> {
        let mut entries = self.entries.clone();
        entries.remove(index);
        self.save(entries)
    }

    fn save(&mut self, entries: Vec<Entry>) -> Result<(), String> {
        let data = Data {
            version: 1,
            entries,
        };
        let updated = serde_json::to_vec(&data).map_err(|_| BAD)?;
        FILE.replace(&updated, |before| Ok(before == self.bytes.as_deref()))?;
        self.bytes = Some(updated);
        self.entries = data.entries;
        Ok(())
    }
}
