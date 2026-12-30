//! A checked prefix and opaque recipe precede the method-specific training stream.
//! The last word binds both to the stream header and its trailing checksum.
use super::{CheckpointScope, CompactSession, Info, MAX_RECIPE_BYTES, Mode, SessionStop, Stop};
use crate::postflop::{
    Session,
    update::{Method, Schedule},
};
use siphasher::sip::SipHasher13;
use std::{
    fs::File,
    hash::{DefaultHasher, Hash, Hasher},
    io::{BufWriter, Write},
    os::unix::fs::FileExt,
    sync::atomic::AtomicBool,
    time::Duration,
};

// Keep the original family marker so older apps recognize an occupied
// slot and reject newer methods by the inner stream version.
const MAGIC: u64 = u64::from_le_bytes(*b"WSLSTOCK");
fn format(scope: CheckpointScope) -> [u64; 2] {
    match scope {
        CheckpointScope::Build => [2, build()],
        // Study envelope and recipe family. The inner stream carries the
        // independent numeric ABI and must agree before we offer a restore.
        CheckpointScope::Study => [3, u64::from_le_bytes(*b"STUDY001")],
    }
}

pub(super) const MAX_MIB: u64 = 2048;
type Header = [u64; 10];
const PREFIX: u64 = size_of::<Header>() as u64;
const CORE_HEADER: u64 = 80;
const OVERHEAD: u64 = CORE_HEADER + 16; // WSST header and both checksums.
const INVALID: &str = "Damaged checkpoint. Review the file before removing it.";
const VERSION: &str = "This checkpoint needs a different WSolver build.";
const IO: &str = "Could not write the checkpoint. Check free space and permissions.";

fn build() -> u64 {
    let mut hash = DefaultHasher::new();
    // Includes package identity, release version and macOS build number.
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).hash(&mut hash);
    // SAFETY: dyld keeps image zero (the running 64-bit Mac executable)
    // mapped with its load commands, including LC_UUID, for the process lifetime.
    #[expect(deprecated, reason = "libc moved these stable Mac bindings to mach2")]
    let commands = unsafe {
        let header = libc::_dyld_get_image_header(0).cast::<libc::mach_header_64>();
        std::slice::from_raw_parts(header.add(1).cast::<u8>(), (*header).sizeofcmds as usize)
    };
    commands.hash(&mut hash);
    hash.finish()
}

fn words<const N: usize>(file: &File, at: u64) -> std::io::Result<[u64; N]> {
    let mut bytes = [[0; 8]; N];
    file.read_exact_at(bytes.as_flattened_mut(), at)?;
    Ok(bytes.map(u64::from_le_bytes))
}

pub(super) fn generation(file: &File, bytes: u64) -> Result<u64, String> {
    if bytes < 8 || words::<1>(file, 0).ok() != Some([MAGIC]) {
        return Err("Unrecognized file in the checkpoint slot. Nothing changed.".into());
    }
    // The last word includes the unique stamp, recipe and payload checksum.
    let [sum] = words(file, bytes - 8).map_err(|_| INVALID)?;
    Ok(sum)
}

fn binding(header: Header, recipe: &[u8], core: Header, trailer: u64) -> u64 {
    let mut hash = SipHasher13::new();
    hash.write(header.map(u64::to_le_bytes).as_flattened());
    hash.write(recipe);
    hash.write(core.map(u64::to_le_bytes).as_flattened());
    hash.write(&trailer.to_le_bytes());
    hash.finish()
}

pub(super) fn write(
    scope: CheckpointScope,
    file: &File,
    stamp: u64,
    recipe: &[u8],
    live: &CompactSession,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let (spot, m) = live.checkpoint_info()?;
    let [format, app] = format(scope);
    let header = [
        MAGIC,
        format,
        app,
        stamp,
        recipe.len() as u64,
        spot.max_memory_mb as u64,
        live.estimated_bytes() as u64,
        m.requested as u64,
        m.storage as u64,
        m.progress.mean_gain_pct.to_bits(),
    ];
    let mut output = BufWriter::with_capacity(64 << 10, file);
    output
        .write_all(header.map(u64::to_le_bytes).as_flattened())
        .map_err(|_| IO)?;
    output.write_all(recipe).map_err(|_| IO)?;
    live.write_scoped(&mut output, scope, cancel)?;
    output.flush().map_err(|_| IO)?;
    let offset = PREFIX + recipe.len() as u64;
    let core = words(file, offset).map_err(|_| IO)?;
    let [trailer] = words(file, offset + CORE_HEADER + m.payload_bytes as u64).map_err(|_| IO)?;
    let sum = binding(header, recipe, core, trailer);
    output
        .write_all(&sum.to_le_bytes())
        .and_then(|_| output.flush())
        .map_err(|_| IO)?;
    if file.metadata().map_err(|_| IO)?.len() != offset + OVERHEAD + m.payload_bytes as u64 {
        return Err(IO.into());
    }
    Ok(())
}

fn mode(value: u64) -> Result<Mode, &'static str> {
    match value {
        0 => Ok(Mode::Physical),
        1 => Ok(Mode::Suits),
        _ => Err(INVALID),
    }
}

pub(super) fn read(scope: CheckpointScope, file: &File, bytes: u64) -> Result<Info, &'static str> {
    let header: Header = words(file, 0).map_err(|_| INVALID)?;
    let [
        _,
        version,
        app,
        _,
        len,
        mb,
        live_bytes,
        requested,
        storage,
        gap,
    ] = header;
    if [version, app] != format(scope) {
        return Err(VERSION);
    }
    if !(1..=MAX_RECIPE_BYTES as u64).contains(&len) || !(1..=MAX_MIB).contains(&mb) {
        return Err(INVALID);
    }
    let fixed = PREFIX + len + OVERHEAD;
    if !(fixed..=fixed + (mb << 20)).contains(&bytes) {
        return Err(INVALID);
    }
    let mut recipe = vec![0; len as usize];
    file.read_exact_at(&mut recipe, PREFIX)
        .map_err(|_| INVALID)?;
    let core: Header = words(file, PREFIX + len).map_err(|_| INVALID)?;
    let [trailer, checksum] = words(file, bytes - 16).map_err(|_| INVALID)?;
    if checksum != binding(header, &recipe, core, trailer) {
        return Err(INVALID);
    }
    let [
        version,
        _,
        payload,
        nanos,
        seconds,
        round,
        cap,
        target,
        _,
        _,
    ] = core;
    let method = Session::checkpoint_method(version).ok_or(VERSION)?;
    if scope == CheckpointScope::Build && method != Method::Standard(Schedule::Stock) {
        return Err(VERSION);
    }
    let bytes_per_cell = match method {
        Method::Standard(_) => 8,
        Method::Predictive(_) => 12,
    };
    let active_seconds = Duration::from_nanos(nanos).as_secs_f64();
    let target = f32::from_bits(u32::try_from(target).map_err(|_| INVALID)?);
    let gap_pct = f64::from_bits(gap);
    let requested = mode(requested)?;
    let storage = mode(storage)?;
    if live_bytes > mb << 20
        || payload > live_bytes
        || !payload.is_multiple_of(bytes_per_cell)
        || payload != bytes - fixed
        || !(1..=100_000).contains(&cap)
        || !(1..=cap).contains(&round)
        || !(round == 1 || round.is_multiple_of(10))
        || !(0.0..3600.0).contains(&active_seconds)
        || !(0.0..=active_seconds).contains(&f64::from_bits(seconds))
        || !target.is_finite()
        || target < 0.
        || !gap_pct.is_finite()
        || gap_pct < 0.
        || (requested == Mode::Physical && storage == Mode::Suits)
    {
        return Err(INVALID);
    }
    let stopped = if gap_pct <= f64::from(target) {
        SessionStop::Stopped(Stop::Target)
    } else if round == cap {
        SessionStop::Stopped(Stop::Iterations)
    } else {
        SessionStop::Paused
    };
    Ok(Info {
        recipe,
        method,
        requested,
        storage,
        active_seconds,
        cap: cap as u32,
        target,
        round: round as u32,
        gap_pct,
        stopped,
        bytes,
        max_memory_mb: mb as usize,
        live_bytes: live_bytes as usize,
    })
}

pub(super) fn offset(info: &Info) -> u64 {
    PREFIX + info.recipe.len() as u64
}
