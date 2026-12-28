//! The review owns the verified bytes. Adding to Library never reopens the source.
use super::*;
use crate::desktop::model::receive;
use std::sync::atomic::AtomicBool;

const HEADER_LIMIT: usize = 64 << 10;
const RESELECT: &str = "The file changed during review. Select it again.";
const PICK: &str = "Choose one regular .wsol file on this Mac. Links aren’t supported.";
const INVALID: &str = "Choose an unmodified .wsol export from this version of WSolver.";

#[derive(PartialEq)]
pub(in crate::desktop::solutions) struct Identity {
    pub setup: Setup,
    snapshot: Box<[u8]>,
}

pub(in crate::desktop::solutions) struct Document {
    pub name: String,
    pub decision: String,
    pub identity: Identity,
    pub summary: receive::Summary,
}

pub(in crate::desktop::solutions) fn open(
    path: &Path,
    cancel: &AtomicBool,
) -> Result<Box<Document>, String> {
    if !path.is_absolute()
        || path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case("wsol"))
    {
        return Err(PICK.into());
    }
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Review cancelled.".into());
    }
    let before = path.symlink_metadata().map_err(|_| PICK)?;
    if !before.is_file() {
        return Err(PICK.into());
    }
    if before.len() > (32 + HEADER_LIMIT + MAX_SNAPSHOT_BYTES) as u64 {
        return Err(
            "File too large. Choose an export with up to 64 KiB of setup and 8 MiB of results."
                .into(),
        );
    }
    let bytes =
        read_regular(path, &before).map_err(|e| if e == CHANGED { RESELECT } else { PICK })?;
    let after = path.symlink_metadata().map_err(|_| RESELECT)?;
    #[cfg(unix)]
    let changed = (
        before.dev(),
        before.ino(),
        before.ctime(),
        before.ctime_nsec(),
    ) != (after.dev(), after.ino(), after.ctime(), after.ctime_nsec())
        || before.nlink() != 1
        || after.nlink() != 1;
    #[cfg(not(unix))]
    let changed = false;
    if changed
        || !after.is_file()
        || before.len() != after.len()
        || after.len() != bytes.len() as u64
        || before.modified().ok() != after.modified().ok()
    {
        return Err(RESELECT.into());
    }
    verify(bytes, MAGIC, cancel).map_err(String::from)
}

pub(in crate::desktop::solutions) fn stored(entry: &Entry) -> Result<Box<Document>, String> {
    let dir = folder(false)?;
    let bytes = current(&dir, entry)?;
    let document = verify(bytes, SHARED, &AtomicBool::new(false))?;
    current(&dir, entry)?;
    Ok(document)
}

fn verify(
    mut bytes: Vec<u8>,
    magic: &[u8; 4],
    cancel: &AtomicBool,
) -> Result<Box<Document>, &'static str> {
    let header = u32::from_le_bytes(bytes.get(28..32).ok_or(INVALID)?.try_into().unwrap()) as usize;
    if header > HEADER_LIMIT {
        return Err("The setup exceeds 64 KiB. Ask for a smaller export.");
    }
    if bytes[12..28] != [0; 16] {
        return Err(INVALID);
    }
    let (saved, report) = envelope(&bytes, magic).map_err(|_| INVALID)?;
    // Require the writer's exact JSON. This also excludes ignored nulls,
    // alternate representations and explicit fields that the writer omits.
    if serde_json::to_vec(&saved).map_err(|_| INVALID)? != bytes[32..32 + header] {
        return Err(INVALID);
    }
    let plain = |text: &str| text.bytes().all(|b| b.is_ascii_graphic() || b == b' ');
    if !valid_export_name(&saved.name) {
        return Err("Ask for a new export with a simple name using printable ASCII characters.");
    }
    let setup = &saved.setup;
    let valid_range = |s: &str| {
        plain(s)
            && s.split(',').count() <= 2048
            && s.split(',')
                .all(|token| !token.trim().is_empty() && token.len() <= 64)
    };
    let fields = [
        &setup.board,
        &setup.pot,
        &setup.stack,
        &setup.bets,
        &setup.target,
        &setup.threads,
    ];
    let valid_menus = setup.menus.as_ref().is_none_or(|m| {
        m.bytes() <= 1024
            && m.streets
                .iter()
                .flatten()
                .flatten()
                .all(|s| plain(&s.bets) && plain(&s.raises))
    });
    if !valid_range(&setup.oop)
        || !valid_range(&setup.ip)
        || !valid_menus
        || fields.iter().any(|s| s.len() > 64 || !plain(s))
    {
        return Err("Ask for a shorter setup with plain card and range text.");
    }
    let summary = receive::check(setup, report, cancel)?;
    let decision = decision(&setup.line).ok_or(INVALID)?;
    bytes.drain(..32 + header);
    Ok(Box::new(Document {
        name: saved.name,
        decision,
        identity: Identity {
            setup: saved.setup,
            snapshot: bytes.into_boxed_slice(),
        },
        summary,
    }))
}

pub(in crate::desktop::solutions) struct Kept {
    pub rows: Vec<Entry>,
    pub slot: usize,
    pub added: bool,
}

impl Document {
    pub fn add(&self, name: String) -> Result<Kept, String> {
        if !valid_export_name(&name) {
            return Err("Choose a simple name of up to 64 characters.".into());
        }
        let dir = folder(true)?;
        let _lock = lock(&dir)?;
        let mut existing = None;
        let mut rows = inspect(&dir, |slot, saved, report| {
            if existing.is_none()
                && saved.setup == self.identity.setup
                && report == self.identity.snapshot.as_ref()
            {
                existing = Some(slot);
            }
        });
        // A match still wins if the name is taken or all slots are occupied.
        if let Some(slot) = existing {
            return Ok(Kept {
                rows,
                slot,
                added: false,
            });
        }
        let slot = available(&rows, &name)?;
        let saved = Saved {
            name,
            setup: self.identity.setup.clone(),
        };
        let mut bytes = encode(&saved, &self.identity.snapshot, 0)?;
        if bytes.len() - 32 - self.identity.snapshot.len() > HEADER_LIMIT {
            return Err("This setup is at the review limit. Use a shorter name.".into());
        }
        bytes[..4].copy_from_slice(SHARED);
        write_slot(&dir, slot, &bytes)?;
        rows.push(Entry {
            slot,
            size: bytes.len(),
            revision: Some(checksum(&bytes)),
            preview: Some(Preview::new(saved, self.summary.board.clone(), true)),
        });
        rows.sort_unstable_by_key(|row| row.slot);
        Ok(Kept {
            rows,
            slot,
            added: true,
        })
    }

    pub fn drill_decision(&self) -> Result<crate::desktop::model::Decision, String> {
        // Restore only after the external size and validation checks in stored().
        let mut study = self
            .identity
            .setup
            .restore(&self.identity.snapshot)
            .map_err(|_| INVALID)?;
        let node = study.decisions.swap_remove(study.entry);
        if node.line_probability <= 0. || node.hands.is_empty() {
            return Err("No playable hands reach this decision. Review the file instead.".into());
        }
        Ok(node)
    }
}
