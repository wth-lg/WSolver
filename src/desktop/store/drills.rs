//! Private, named postflop practice sets. The revision also identifies an
//! entry after every change. A recycled name cannot match an old selection.
use super::{private::ArchiveFile, valid_name};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wsolver::table::sampled::six::flop::Exercise;

pub const CAPACITY: usize = 24;
pub const NAME_LIMIT: usize = 32;
const CHANGED: &str = "Saved drills changed. Reload to see the current names or save a new copy.";
const INVALID: &str =
    "The saved drills are damaged or from another version. The file is unchanged.";
const FILE: ArchiveFile = ArchiveFile {
    folder: "Postflop drills",
    name: "decisions.json",
    limit: 128 * 1024,
    changed: CHANGED,
};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    id: u64,
    pub name: String,
    pub exercise: Exercise,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    version: u32,
    revision: u64,
    entries: Vec<Entry>,
}

pub struct Book {
    original: Option<Vec<u8>>,
    data: Archive,
}

fn valid(name: &str) -> bool {
    valid_name(name)
        && name.chars().count() <= NAME_LIMIT
        && !name.chars().any(|c| c != ' ' && c.is_whitespace())
}

impl Book {
    pub fn entries(&self) -> &[Entry] {
        &self.data.entries
    }

    pub fn load() -> Result<Self, String> {
        let original = FILE.read()?;
        let Some(bytes) = &original else {
            return Ok(Self {
                original,
                data: Archive {
                    version: 1,
                    revision: 0,
                    entries: vec![],
                },
            });
        };
        let data: Archive = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if data.version != 1
            || data.revision == 0
            || data.entries.len() > CAPACITY
            || serde_json::from_slice::<serde_json::Value>(bytes).map_err(|_| INVALID)?
                != serde_json::to_value(&data).map_err(|_| INVALID)?
        {
            return Err(INVALID.into());
        }
        let mut last = data.revision;
        let mut names = HashSet::new();
        for item in &data.entries {
            if item.id == 0
                || item.id > last
                || !valid(&item.name)
                || !names.insert(item.name.to_lowercase())
                || item.exercise.preview().is_err()
            {
                return Err(INVALID.into());
            }
            last = item.id - 1;
        }
        Ok(Self { original, data })
    }

    pub fn create(&mut self, name: &str, exercise: &Exercise) -> Result<(), String> {
        self.write(None, Some((name, exercise)))
    }
    pub fn rename(&mut self, entry: &Entry, name: &str) -> Result<(), String> {
        self.write(Some(entry), Some((name, &entry.exercise)))
    }
    pub fn replace(&mut self, entry: &Entry, exercise: &Exercise) -> Result<(), String> {
        self.write(Some(entry), Some((&entry.name, exercise)))
    }
    pub fn delete(&mut self, entry: &Entry) -> Result<(), String> {
        self.write(Some(entry), None)
    }

    fn write(&mut self, old: Option<&Entry>, new: Option<(&str, &Exercise)>) -> Result<(), String> {
        let mut next = self.data.clone();
        next.revision = next.revision.checked_add(1).ok_or(INVALID)?;
        if let Some(old) = old {
            let i = next
                .entries
                .iter()
                .position(|item| item == old)
                .ok_or(CHANGED)?;
            next.entries.remove(i);
        }
        if let Some((name, exercise)) = new {
            if !valid(name) {
                return Err(format!(
                    "Use 1–{NAME_LIMIT} characters with no outer spaces or line breaks."
                ));
            }
            if next
                .entries
                .iter()
                .any(|e| e.name.to_lowercase() == name.to_lowercase())
            {
                return Err("That name is taken. Choose another.".into());
            }
            if next.entries.len() >= CAPACITY {
                return Err("Delete a saved drill to make room for another.".into());
            }
            exercise.preview()?;
            next.entries.insert(
                0,
                Entry {
                    id: next.revision,
                    name: name.into(),
                    exercise: exercise.clone(),
                },
            );
        }
        let bytes = serde_json::to_vec(&next).map_err(|_| INVALID)?;
        FILE.replace(&bytes, |before| Ok(before == self.original.as_deref()))?;
        self.original = Some(bytes);
        self.data = next;
        Ok(())
    }
}
