//! Versioned study inputs. Readers see the last complete rename. Writers
//! lock a separate file so replacing the JSON never drops the shared lock.
#[expect(dead_code, reason = "Named postflop drills precede the desktop picker")]
pub(super) mod drills;
pub(super) mod plans;
pub(super) mod private;
pub(super) mod reports;
#[expect(
    dead_code,
    reason = "Personal drill storage precedes its desktop caller"
)]
pub mod sets;
use super::model::Setup;
use chop_solver::{
    cards::{card_name, parse_board},
    range::parse_range,
};
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    collections::HashSet,
    env,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 32 << 20;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub name: String,
    pub setup: Setup,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    version: u32,
    spots: Vec<Saved>,
}

pub(super) fn directory() -> Result<PathBuf, String> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("Library/Application Support/WSolver"))
        .ok_or_else(|| "Set HOME to an absolute folder to use saved spots.".into())
}

fn read(path: &Path) -> Result<Vec<Saved>, String> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Ok(meta) if meta.is_file() && meta.len() <= MAX_BYTES => {}
        _ => return Err("Expected a readable spots.json file up to 32 MiB.".into()),
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("spots.json exceeds 32 MiB.".into());
    }
    let archive: Archive = serde_json::from_slice(&bytes)
        .map_err(|_| "Cannot read spots.json. Check the file format.")?;
    if archive.version != VERSION {
        return Err("This version of WSolver cannot open this library.".into());
    }
    let mut names = HashSet::new();
    for spot in &archive.spots {
        if !valid_name(&spot.name)
            || !names.insert(spot.name.to_lowercase())
            || validate_stored(&spot.setup).is_err()
        {
            return Err("A saved name or setup is invalid. Check spots.json.".into());
        }
    }
    Ok(archive.spots)
}

// Older archives had no combined Study limit. Validate equivalent values
// in a compact copy. Edits, conditional deletes and writes use the original.
fn validate_stored(setup: &Setup) -> Result<(), String> {
    if setup.check_size().is_ok() {
        return setup.validate();
    }
    let board = parse_board(&setup.board)?;
    if !(3..=5).contains(&board.len()) {
        return Err("Expected a flop, turn or river.".into());
    }
    let mut check = setup.clone();
    // Padding on otherwise valid amounts and boards can itself exceed the cap.
    check.board = board
        .iter()
        .copied()
        .map(card_name)
        .collect::<Vec<_>>()
        .join(" ");
    let amount = |s: &str| {
        s.trim()
            .parse::<f32>()
            .map(|n| n.to_string())
            .map_err(|e| e.to_string())
    };
    check.pot = amount(&setup.pot)?;
    check.stack = amount(&setup.stack)?;
    check.target = amount(&setup.target)?;
    check.threads = setup
        .threads
        .trim()
        .parse::<usize>()
        .map_err(|e| e.to_string())?
        .to_string();
    check.bets = setup
        .bets
        .splitn(3, ',')
        .map(amount)
        .collect::<Result<Vec<_>, _>>()?
        .join(",");
    // The public line is resolved on open, not during setup validation.
    check.line.clear();
    for range in [&mut check.oop, &mut check.ip] {
        *range = parse_range(range, &board)?
            .into_iter()
            .map(|combo| {
                let [a, b] = combo.cards.map(card_name);
                format!("{a}{b}:{}", combo.weight)
            })
            .collect::<Vec<_>>()
            .join(",");
    }
    check.validate()
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= 64
        && !name.contains(char::is_control)
}

pub fn load() -> Result<Vec<Saved>, String> {
    read(&directory()?.join("spots.json"))
}

pub fn save(spot: Saved) -> Result<Vec<Saved>, String> {
    if !valid_name(&spot.name) {
        return Err("Enter a name of up to 64 characters.".into());
    }
    spot.setup.validate()?;
    update(|spots| {
        if spots
            .iter()
            .any(|s| s.name.to_lowercase() == spot.name.to_lowercase())
        {
            return Err("That name is taken. Choose a different one.".into());
        }
        spots.insert(0, spot);
        Ok(())
    })
}

pub fn delete(spot: &Saved) -> Result<Vec<Saved>, String> {
    update(|spots| {
        let index = spots
            .iter()
            .position(|s| s == spot)
            .ok_or("This spot changed. Refresh the library.")?;
        spots.remove(index);
        Ok(())
    })
}

pub(super) fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    options.mode(0o600);
    options
}

fn update(edit: impl FnOnce(&mut Vec<Saved>) -> Result<(), String>) -> Result<Vec<Saved>, String> {
    let dir = directory()?;
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder
        .recursive(true)
        .create(&dir)
        .map_err(|e| e.to_string())?;
    let lock = private_file()
        .create(true)
        .truncate(false)
        .open(dir.join("spots.lock"))
        .map_err(|e| e.to_string())?;
    lock.try_lock()
        .map_err(|_| "Cannot lock saved spots. Try again in a moment.")?;
    let path = dir.join("spots.json");
    let mut spots = read(&path)?;
    edit(&mut spots)?;
    let archive = Archive {
        version: VERSION,
        spots,
    };
    let json = serde_json::to_vec_pretty(&archive).map_err(|e| e.to_string())?;
    if json.len() as u64 > MAX_BYTES {
        return Err("This would exceed the 32 MiB library limit.".into());
    }
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = dir.join(format!(".spots-{stamp}.tmp"));
    let mut stage = private_file()
        .create_new(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    if let Err(e) = stage
        .write_all(&json)
        .and_then(|()| stage.sync_all())
        .and_then(|()| fs::rename(&tmp, &path))
    {
        let _ = fs::remove_file(tmp);
        return Err(e.to_string());
    }
    Ok(archive.spots)
}
