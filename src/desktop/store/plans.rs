//! Local betting rules. Serialize writers on the private folder and replace only
//! the complete archive the user saw.
use super::{private::ArchiveFile, valid_name};
use crate::desktop::model::menus::Menus;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const CAPACITY: usize = 16;
pub const NAME_LIMIT: usize = 24;
const LIMIT: u64 = 128 * 1024;
const FILE: ArchiveFile = ArchiveFile {
    folder: "Betting plans",
    name: "plans.json",
    limit: LIMIT,
    changed: CHANGED,
};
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
        Self::decode(FILE.read()?.as_deref())
    }

    fn decode(bytes: Option<&[u8]>) -> Result<Self, String> {
        let empty = Self {
            version: 1,
            revision: 0,
            entries: vec![],
        };
        let Some(bytes) = bytes else { return Ok(empty) };
        let book: Self = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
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
        FILE.replace(&data, |bytes| Ok(Self::decode(bytes)? == *self))?;
        *self = next;
        Ok(())
    }
}

fn name_ok(name: &str) -> bool {
    valid_name(name) && name.chars().count() <= NAME_LIMIT
}
