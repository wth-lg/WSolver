//! cargo run --locked --release --example live_rounds -- 4
//! Compare an in-memory restart after ten rounds with one uninterrupted solve.
//! The byte stream is for the same build. Mac study files also include a setup and a name.
use std::{
    ops::ControlFlow::{Break, Continue},
    sync::atomic::AtomicBool,
    time::Instant,
};
use wsolver::{
    Spot,
    navigation::{CompactSession, CompactStep, Tree},
    postflop::{
        sharing::Mode,
        update::{METHODS, Method},
    },
};

const HORIZON: u32 = 40;
static CANCEL: AtomicBool = AtomicBool::new(false);
type Result<T> = std::result::Result<T, String>;

fn micros(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e6
}

// Compare both seats and every reported opening combo, excluding the clock.
fn report(session: &CompactSession, round: u32, method: Method) -> Result<Vec<u8>> {
    let (_, m) = session.checkpoint_info()?;
    let p = m.progress;
    if p.iterations != round || m.method != method || m.max_iterations != HORIZON {
        return Err(format!("Expected {method:?} at round {round} of {HORIZON}"));
    }
    serde_json::to_vec(&(p.ev, p.best_response_ev, p.gain, m.root_policy, m.nodes))
        .map_err(|error| error.to_string())
}

fn finish(session: &mut CompactSession, mut gap10: Option<f64>) -> Result<[f64; 3]> {
    let mut gap20 = None;
    let step = session.advance(HORIZON, 0., &CANCEL, |p| {
        match p.iterations {
            10 => gap10 = Some(p.exploitability_pct),
            20 => gap20 = Some(p.exploitability_pct),
            _ => (),
        }
        Continue(())
    })?;
    if !matches!(step, CompactStep::Solved(_)) {
        return Err("Unexpected pause before round 40".into());
    }
    Ok([
        gap10.ok_or("No measurement at 10")?,
        gap20.ok_or("No measurement at 20")?,
        session.checkpoint_info()?.1.progress.mean_gain_pct,
    ])
}

fn compare(spot: &Spot, method: Method, name: &str) -> Result<()> {
    let new = || Tree::new(spot.clone())?.compact_session(method, Mode::Suits, &CANCEL);
    let start = Instant::now();
    let mut first = new()?;
    let CompactStep::Paused(progress) = first.advance(HORIZON, 0., &CANCEL, |p| {
        if p.iterations == 10 {
            Break(())
        } else {
            Continue(())
        }
    })?
    else {
        return Err("Stopped before the planned pause".into());
    };
    let initial = micros(start);
    let gap10 = progress.exploitability_pct;
    let (original, measurement) = first.checkpoint_info()?;
    let payload = measurement.payload_bytes;
    let tree_input = original.clone();
    let profile = report(&first, 10, method)?;

    let start = Instant::now();
    let mut bytes = Vec::new();
    first.write_checkpoint(&mut bytes, &CANCEL)?;
    let encode = micros(start);
    drop(first);

    let start = Instant::now();
    let (mut resumed, step) =
        Tree::new(tree_input)?.restore_compact_session(bytes.as_slice(), Mode::Suits, &CANCEL)?;
    let restore = micros(start);
    if !matches!(step, CompactStep::Paused(p) if p.exploitability_pct == gap10)
        || report(&resumed, 10, method)? != profile
    {
        return Err(format!("{name} changed at round 10"));
    }

    let start = Instant::now();
    let gaps = finish(&mut resumed, Some(gap10))?;
    let next = micros(start);
    let result = report(&resumed, HORIZON, method)?;
    drop(resumed);

    let start = Instant::now();
    let mut clean = new()?;
    let reference = finish(&mut clean, None)?;
    let fresh = micros(start);
    if gaps != reference || report(&clean, HORIZON, method)? != result {
        return Err(format!("{name} diverged after restart"));
    }
    let [gap10, gap20, gap40] = gaps;
    println!(
        "{name:<8} {gap10:12.8} {gap20:12.8} {gap40:12.8} {payload:10} {:10} {initial:10.1} {encode:9.1} {restore:10.1} {next:10.1} {fresh:10.1}",
        bytes.len()
    );
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let threads = args
        .next()
        .map_or(Some(4), |s| s.parse::<usize>().ok())
        .filter(|n| (1..=64).contains(n) && args.next().is_none())
        .ok_or("Usage: live_rounds [threads from 1 to 64]")?;
    for input in [
        include_bytes!("river.json").as_slice(),
        include_bytes!("turn.json"),
    ] {
        let mut spot: Spot = wsolver::from_json(input)?;
        spot.threads = threads;
        spot.max_iterations = HORIZON;
        spot.target_exploitability = 0.;
        spot.max_seconds = Some(60.);
        println!(
            "{}   {threads} requested threads   gap in % of pot   wall times in microseconds",
            spot.board
        );
        println!(
            "Method        Gap10%       Gap20%       Gap40%  Learned_B   Stream_B     Init10    Encode    Restore      11-40       1-40"
        );
        for &(method, name, _) in METHODS {
            compare(&spot, method, name)?;
        }
    }
    Ok(())
}
