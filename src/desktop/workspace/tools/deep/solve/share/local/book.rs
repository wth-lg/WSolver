use super::super::unpack;
use crate::desktop::store::{private::ArchiveFile, valid_name};
use serde::{Deserialize, Serialize};
use wsolver::table::external::Study;

pub(super) const MAX: usize = 24;
const CHANGED: &str = "Preflop setups changed in another window. Reload to see them.";
const INVALID: &str = "These setups are damaged or from another version. The file was left alone.";
const FILE: ArchiveFile = ArchiveFile {
    folder: "Preflop setups",
    name: "decisions.json",
    changed: CHANGED,
    limit: 256 * 1024,
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub name: String,
    pub study: Study,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Book {
    version: u32,
    revision: u64,
    pub entries: Vec<Entry>,
}

fn name_ok(name: &str) -> bool {
    valid_name(name) && name.chars().count() <= 32
}

impl Book {
    pub fn load() -> Result<Self, String> {
        Self::read(FILE.read()?.as_deref())
    }

    fn read(bytes: Option<&[u8]>) -> Result<Self, String> {
        let Some(bytes) = bytes else {
            return Ok(Self {
                version: 1,
                revision: 0,
                entries: Vec::new(),
            });
        };
        let file: Self = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if file.version != 1 || file.revision == 0 || file.entries.len() > MAX {
            return Err(INVALID.into());
        }
        let mut names = std::collections::HashSet::new();
        for item in &file.entries {
            if !name_ok(&item.name)
                || !names.insert(item.name.to_lowercase())
                || unpack(item.study.clone()).is_err()
            {
                return Err(INVALID.into());
            }
        }
        Ok(file)
    }

    pub fn check(&self) -> Result<(), String> {
        if Self::load()? != *self {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    fn validate_name(&self, name: &str, index: Option<usize>) -> Result<(), String> {
        if !name_ok(name) {
            return Err("Enter up to 32 characters without spaces at the ends.".into());
        }
        if self
            .entries
            .iter()
            .enumerate()
            .any(|(i, x)| Some(i) != index && x.name.to_lowercase() == name.to_lowercase())
        {
            return Err("This name is in use. Choose another.".into());
        }
        Ok(())
    }

    pub fn rename(&mut self, index: usize, name: &str) -> Result<(), String> {
        self.validate_name(name, Some(index))?;
        let mut next = self.clone();
        next.entries[index].name = name.to_owned();
        self.replace(next)
    }

    pub fn remove(&mut self, index: usize) -> Result<(), String> {
        let mut next = self.clone();
        next.entries.remove(index);
        self.replace(next)
    }

    pub fn save(&mut self, name: &str, study: Study) -> Result<(), String> {
        self.validate_name(name, None)?;
        if self.entries.len() >= MAX {
            return Err(
                "There are already 24 saved setups. Open one and choose Manage to remove it."
                    .into(),
            );
        }
        unpack(study.clone())?;
        let mut next = self.clone();
        next.entries.insert(
            0,
            Entry {
                name: name.to_owned(),
                study,
            },
        );
        self.replace(next)
    }

    fn replace(&mut self, mut next: Self) -> Result<(), String> {
        next.revision = next.revision.checked_add(1).ok_or(INVALID)?;
        FILE.replace(&serde_json::to_vec(&next).map_err(|_| INVALID)?, |b| {
            Ok(Self::read(b)? == *self)
        })?;
        *self = next;
        Ok(())
    }
}
