use super::{Answer, CLOSE, Grade, Journal, LIMIT, Saving, chips};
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

const SUMMARY_BYTES: usize = 64 * 1024;
// At most 200 records with four public actions and five choices each.
const MAX_BYTES: usize = 512 * 1024;
// Chop caps both the initial pot and each stack at this amount.
// The largest possible swing spans the pot and both stacks.
pub(super) const MAX_CHIPS: f32 = 1e7;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    save_details: Option<bool>,
    answers: Vec<Answer>,
}

impl Archive {
    fn decode(bytes: &[u8]) -> Result<(Saving, Vec<Answer>), &'static str> {
        // Serde accepts positional arrays for structs. Only named records can
        // grant consent. Decode the original bytes too, to reject duplicate keys.
        let json: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        let rows = json["answers"].as_array().ok_or(INVALID)?;
        if rows.len() > LIMIT
            || !rows.iter().all(|row| {
                let grade = &row["grade"];
                grade.is_string() || grade["close"].is_number() || grade["lower"].is_number()
            })
        {
            return Err(INVALID);
        }
        let mode = match json["version"].as_u64() {
            Some(1)
                if bytes.len() <= SUMMARY_BYTES
                    && json.get("save_details").is_none()
                    && rows.iter().all(|row| row.get("details").is_none()) =>
            {
                Saving::Summaries
            }
            Some(2) if json["save_details"] == true => Saving::Details,
            _ => return Err(INVALID),
        };
        for details in rows.iter().filter_map(|row| row.get("details")) {
            if !details
                .get("compact")
                .is_some_and(|m| m.is_null() || m.is_string())
            {
                return Err(INVALID);
            }
            for (field, max) in [
                ("line", 4),
                ("choices", crate::desktop::model::menus::MAX_ACTIONS),
            ] {
                let moves = details[field].as_array().ok_or(INVALID)?;
                if moves.len() > max || !moves.iter().all(|m| m["action"]["kind"].is_string()) {
                    return Err(INVALID);
                }
            }
        }
        let file: Self = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if !file.answers.iter().all(valid) {
            return Err(INVALID);
        }
        Ok((mode, file.answers))
    }

    fn encode(mode: Saving, rows: &[Answer]) -> Result<Vec<u8>, &'static str> {
        let mut answers = rows.to_vec();
        let (version, save_details, limit) = match mode {
            Saving::Summaries => {
                for a in &mut answers {
                    a.details = None;
                }
                (1, None, SUMMARY_BYTES)
            }
            Saving::Details => (2, Some(true), MAX_BYTES),
        };
        if answers.len() > LIMIT || !answers.iter().all(valid) {
            return Err(FAILED);
        }
        let bytes = serde_json::to_vec(&Self {
            version,
            save_details,
            answers,
        })
        .map_err(|_| FAILED)?;
        if bytes.len() > limit {
            return Err(FAILED);
        }
        Ok(bytes)
    }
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
        && answer.details.as_ref().is_none_or(|d| d.valid(answer))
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
        Ok(m) if m.is_file() && m.len() <= MAX_BYTES as u64 => {}
        _ => return Err(INVALID),
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| INVALID)?;
    if bytes.len() > MAX_BYTES {
        return Err(INVALID);
    }
    Ok(Some(bytes))
}

fn load() -> Result<Journal, &'static str> {
    let Some(bytes) = read(&directory()?.join("practice.json"))? else {
        return Ok(Journal::default());
    };
    let (mode, answers) = Archive::decode(&bytes)?;
    Ok(Journal {
        answers,
        saved: Some((mode, bytes)),
        error: None,
    })
}

fn update(
    previous: Option<&[u8]>,
    answers: Option<(Saving, &[Answer])>,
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
    let Some((mode, rows)) = answers else {
        fs::remove_file(path).map_err(|_| FAILED)?;
        return Ok(None);
    };
    let bytes = Archive::encode(mode, rows)?;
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

    pub(super) fn mode(&self) -> Option<Saving> {
        self.saved.as_ref().map(|(mode, _)| *mode)
    }

    pub(super) fn persist(&mut self, mode: Option<Saving>) -> bool {
        if self.error.is_some() {
            return false;
        }
        match update(
            self.saved.as_ref().map(|(_, bytes)| bytes.as_slice()),
            mode.map(|m| (m, self.answers.as_slice())),
        ) {
            Ok(bytes) => {
                self.saved = mode.zip(bytes);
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
