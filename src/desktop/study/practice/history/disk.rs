use super::{Answer, CLOSE, Grade, Journal, LIMIT, chips};
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    env,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

const MAX_BYTES: u64 = 64 * 1024;
// Chop caps both the initial pot and each stack at this amount.
// The largest possible swing spans the pot and both stacks.
const MAX_CHIPS: f32 = 1e7;
const INVALID: &str =
    "Cannot read practice.json. The file is unchanged. Check its format and reopen WSolver.";
const FAILED: &str =
    "Could not update practice.json. Saving paused. Check permissions and reopen WSolver.";
const CHANGED: &str =
    "Practice history changed on disk. Saving paused. Reopen WSolver to load the latest copy.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    version: u8,
    answers: Vec<Answer>,
}

fn valid(answer: &Answer) -> bool {
    let mut seen = [false; 52];
    let cards = answer.board.iter().chain(&answer.hand);
    let choice = matches!(answer.choice.as_str(), "Check" | "Fold")
        || ["Call ", "Bet ", "Raise to ", "All-in to "]
            .iter()
            .any(|prefix| {
                answer.choice.strip_prefix(prefix).is_some_and(|n| {
                    n.parse::<f32>()
                        .is_ok_and(|v| v > 0. && v <= MAX_CHIPS && chips(v) == n)
                })
            });
    (3..=5).contains(&answer.board.len())
        && cards
            .copied()
            .all(|c| c < 52 && !std::mem::replace(&mut seen[c as usize], true))
        && choice
        && match answer.grade {
            Grade::Best | Grade::Missed => true,
            Grade::Close(loss) => (0.0..=CLOSE).contains(&loss),
            Grade::Lower(loss) => loss > CLOSE && loss <= 3. * MAX_CHIPS,
        }
}

fn directory() -> Result<PathBuf, &'static str> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("Library/Application Support/WSolver"))
        .ok_or("Practice is in memory. Set an absolute home directory to save history.")
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, &'static str> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= MAX_BYTES => {}
        _ => return Err(INVALID),
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| INVALID)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(INVALID);
    }
    Ok(Some(bytes))
}

fn load() -> Result<Journal, &'static str> {
    let Some(bytes) = read(&directory()?.join("practice.json"))? else {
        return Ok(Journal::default());
    };
    // Serde accepts positional arrays for structs. Only named records can
    // indicate opt-in. Decode the original bytes to reject duplicate keys too.
    let json: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    let rows = json["answers"].as_array().ok_or(INVALID)?;
    if rows.len() > LIMIT || !rows.iter().all(serde_json::Value::is_object) {
        return Err(INVALID);
    }
    let file: Archive = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    if file.version != 1 || !file.answers.iter().all(valid) {
        return Err(INVALID);
    }
    Ok(Journal {
        answers: file.answers,
        saved: Some(bytes),
        error: None,
    })
}

fn update(
    previous: Option<&[u8]>,
    answers: Option<&[Answer]>,
) -> Result<Option<Vec<u8>>, &'static str> {
    let dir = directory()?;
    let mut builder = DirBuilder::new();
    let mut private = OpenOptions::new();
    private.write(true);
    #[cfg(unix)]
    {
        builder.mode(0o700);
        private.mode(0o600);
    }
    builder.recursive(true).create(&dir).map_err(|_| FAILED)?;
    let lock = private
        .create(true)
        .truncate(false)
        .open(dir.join("practice.lock"))
        .map_err(|_| FAILED)?;
    lock.try_lock().map_err(
        |_| "History is busy. Saving paused. Close other copies of WSolver and reopen this window.",
    )?;
    let path = dir.join("practice.json");
    // Compare under the writer lock, including before an explicit deletion.
    if read(&path)?.as_deref() != previous {
        return Err(CHANGED);
    }
    let Some(rows) = answers else {
        fs::remove_file(path).map_err(|_| FAILED)?;
        return Ok(None);
    };
    let file = Archive {
        version: 1,
        answers: rows.to_vec(),
    };
    let bytes = serde_json::to_vec(&file).map_err(|_| FAILED)?;
    if bytes.len() as u64 > MAX_BYTES || !rows.iter().all(valid) {
        return Err(FAILED);
    }
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = dir.join(format!(".practice-{stamp}.tmp"));
    let mut stage = private.create_new(true).open(&tmp).map_err(|_| FAILED)?;
    if stage
        .write_all(&bytes)
        .and_then(|()| stage.sync_all())
        .and_then(|()| fs::rename(&tmp, path))
        .is_err()
    {
        let _ = fs::remove_file(tmp);
        return Err(FAILED);
    }
    Ok(Some(bytes))
}

impl Journal {
    pub(in super::super) fn load() -> Self {
        load().unwrap_or_else(|reason| Self {
            error: Some(reason),
            ..Self::default()
        })
    }

    pub(super) fn persist(&mut self, enabled: bool) -> bool {
        match update(
            self.saved.as_deref(),
            enabled.then_some(self.answers.as_slice()),
        ) {
            Ok(bytes) => {
                self.saved = bytes;
                self.error = None;
                true
            }
            Err(reason) => {
                self.error = Some(reason);
                false
            }
        }
    }
}
