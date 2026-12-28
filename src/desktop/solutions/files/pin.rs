//! A Home shortcut identifies one local save, including its creation stamp,
//! setup, decision and report through the shelf's whole-file revision.
use super::*;
use crate::history::Date;

const NAME: &str = "practice.pin";
const SIZE: usize = 4 + 1 + 8;
const STALE: &str = "The pin or goal changed. Reload before trying again.";

#[derive(Clone, PartialEq)]
pub(in crate::desktop::solutions) struct Goal {
    pub name: String,
    pub date: Option<Date>,
}

impl Goal {
    pub fn new(name: &str, date: &str) -> Result<Self, &'static str> {
        if !store::valid_name(name) || name.contains(['\u{2028}', '\u{2029}']) {
            return Err("Use 1–64 characters with no spaces at either end.");
        }
        let date = if date.is_empty() {
            None
        } else {
            Some(Date::parse(date).ok_or("Enter a real date as YYYY-MM-DD or clear the date.")?)
        };
        Ok(Self {
            name: name.to_owned(),
            date,
        })
    }
}

#[derive(Clone, Default, PartialEq)]
pub(in crate::desktop::solutions) enum Pin {
    #[default]
    Empty,
    Saved(usize, u64, Option<Goal>),
    Damaged,
}

impl Pin {
    pub fn load() -> Self {
        folder(false)
            .and_then(|dir| Self::read(&dir))
            .unwrap_or(Self::Damaged)
    }

    fn read(dir: &Path) -> Result<Self, String> {
        let file = dir.join(NAME);
        let meta = match file.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::Empty),
            Ok(m) if m.is_file() => m,
            _ => return Err(ACCESS.into()),
        };
        // Plain pins retain the original format. A goal adds a checksum,
        // optional ISO date, newline and at most 64 UTF-8 characters.
        if !(SIZE as u64..=SIZE as u64 + 8 + 11 + 64 * 4).contains(&meta.len()) {
            return Ok(Self::Damaged);
        }
        let bytes = read_regular(&file, &meta)?;
        Ok(Self::decode(&bytes).unwrap_or(Self::Damaged))
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let slot = usize::from(bytes[4]);
        if !(1..=SLOTS).contains(&slot) {
            return None;
        }
        let goal = match &bytes[..4] {
            b"WSP\x01" if bytes.len() == SIZE => None,
            b"WSP\x02" => {
                let (body, sum) = bytes.split_last_chunk()?;
                if u64::from_le_bytes(*sum) != checksum(body) {
                    return None;
                }
                let (date, name) = std::str::from_utf8(body.get(SIZE..)?)
                    .ok()?
                    .split_once('\n')?;
                Some(Goal::new(name, date).ok()?)
            }
            _ => return None,
        };
        Some(Self::Saved(
            slot,
            u64::from_le_bytes(bytes[5..SIZE].try_into().unwrap()),
            goal,
        ))
    }

    pub fn matches(&self, entry: &Entry) -> bool {
        matches!(*self, Self::Saved(slot, rev, _) if slot == entry.slot && Some(rev) == entry.revision)
    }

    fn reference(&self) -> Result<Entry, String> {
        let Self::Saved(slot, revision, _) = *self else {
            return Err(STALE.into());
        };
        Ok(Entry {
            slot,
            revision: Some(revision),
            size: 0,
            preview: None,
        })
    }

    pub fn preview(&self) -> Result<Entry, String> {
        let mut entry = self.reference()?;
        let bytes = current(&folder(false)?, &entry)?;
        let (saved, _) = decode(&bytes)?;
        let cards = saved.setup.cards().map_err(|_| INVALID)?;
        entry.size = bytes.len();
        entry.preview = Some(Preview::new(saved, cards, false));
        Ok(entry)
    }

    pub fn change(self, selected: Option<&Entry>) -> Result<Self, String> {
        if let Some(entry) = selected {
            let (_, study) = reopen(entry)?;
            if study.decisions[study.entry].hands.is_empty() {
                return Err("No hands reach this decision. Choose an earlier step.".into());
            }
        }
        self.commit(selected, None)
    }

    pub fn set_goal(&self, goal: Option<Goal>) -> Result<Self, String> {
        self.commit(Some(&self.reference()?), goal)
    }

    fn commit(&self, selected: Option<&Entry>, goal: Option<Goal>) -> Result<Self, String> {
        let dir = folder(false)?;
        let _lock = lock(&dir)?;
        if Self::read(&dir)? != *self {
            return Err(STALE.into());
        }
        let file = dir.join(NAME);
        let Some(entry) = selected else {
            fs::remove_file(file).map_err(|_| ACCESS)?;
            return Ok(Self::Empty);
        };
        current(&dir, entry)?;
        let revision = entry.revision.ok_or(CHANGED)?;
        let mut bytes = b"WSP\x01".to_vec();
        bytes.push(entry.slot as u8);
        bytes.extend(revision.to_le_bytes());
        if let Some(goal) = &goal {
            bytes[3] = 2;
            let date = goal.date.map(|d| d.to_string()).unwrap_or_default();
            bytes.extend(date.as_bytes());
            bytes.push(b'\n');
            bytes.extend(goal.name.as_bytes());
            bytes.extend(checksum(&bytes).to_le_bytes());
        }
        let temp = dir.join(format!(".pin-{}.tmp", stamp()));
        let mut stage = store::private_file()
            .create_new(true)
            .open(&temp)
            .map_err(|_| ACCESS)?;
        if stage
            .write_all(&bytes)
            .and_then(|_| stage.sync_all())
            .and_then(|_| fs::rename(&temp, file))
            .is_err()
        {
            let _ = fs::remove_file(temp);
            return Err("Could not save the pin. Check free space and folder access.".into());
        }
        Ok(Self::Saved(entry.slot, revision, goal))
    }
}
