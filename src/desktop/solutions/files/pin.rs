//! A Home shortcut identifies one local save, including its creation stamp,
//! setup, decision and report through the shelf's whole-file revision.
use super::*;

const NAME: &str = "practice.pin";
const SIZE: usize = 4 + 1 + 8;
const STALE: &str = "The practice pin changed. Refresh and try again.";

#[derive(Clone, Copy, Default, PartialEq)]
pub(in crate::desktop::solutions) enum Pin {
    #[default]
    Empty,
    Saved(usize, u64),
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
        if meta.len() != SIZE as u64 {
            return Ok(Self::Damaged);
        }
        let bytes = read_regular(&file, &meta)?;
        let slot = usize::from(bytes[4]);
        if !bytes.starts_with(b"WSP\x01") || !(1..=SLOTS).contains(&slot) {
            return Ok(Self::Damaged);
        }
        Ok(Self::Saved(
            slot,
            u64::from_le_bytes(bytes[5..].try_into().unwrap()),
        ))
    }

    pub fn matches(self, entry: &Entry) -> bool {
        matches!(self, Self::Saved(slot, rev) if slot == entry.slot && Some(rev) == entry.revision)
    }

    pub fn preview(self) -> Result<Entry, String> {
        let Self::Saved(slot, revision) = self else {
            return Err(STALE.into());
        };
        let mut entry = Entry {
            slot,
            revision: Some(revision),
            size: 0,
            preview: None,
        };
        let bytes = current(&folder(false)?, &entry)?;
        let (saved, _) = decode(&bytes)?;
        let cards = saved.setup.cards().map_err(|_| INVALID)?;
        entry.size = bytes.len();
        entry.preview = Some(Preview::new(saved, cards, false));
        Ok(entry)
    }

    pub fn change(self, selected: Option<&Entry>) -> Result<Self, String> {
        let dir = folder(false)?;
        if let Some(entry) = selected {
            let (_, study) = reopen(entry)?;
            if study.decisions[study.entry].hands.is_empty() {
                return Err("No hands reach this decision. Choose an earlier step.".into());
            }
        }
        let _lock = lock(&dir)?;
        if Self::read(&dir)? != self {
            return Err(STALE.into());
        }
        let file = dir.join(NAME);
        let Some(entry) = selected else {
            fs::remove_file(file).map_err(|_| ACCESS)?;
            return Ok(Self::Empty);
        };
        current(&dir, entry)?;
        let revision = entry.revision.ok_or(CHANGED)?;
        let temp = dir.join(format!(".pin-{}.tmp", stamp()));
        let mut stage = store::private_file()
            .create_new(true)
            .open(&temp)
            .map_err(|_| ACCESS)?;
        if stage
            .write_all(b"WSP\x01")
            .and_then(|_| stage.write_all(&[entry.slot as u8]))
            .and_then(|_| stage.write_all(&revision.to_le_bytes()))
            .and_then(|_| stage.sync_all())
            .and_then(|_| fs::rename(&temp, file))
            .is_err()
        {
            let _ = fs::remove_file(temp);
            return Err("Could not save the pin. Check free space and folder access.".into());
        }
        Ok(Self::Saved(entry.slot, revision))
    }
}
