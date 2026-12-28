//! Build cash studies offline, publishing only target-qualified, reopened results.
//! Set WSOLVER_CASH_DIR to a fresh empty directory on the Mac, then run
//! cargo test --offline --locked --release --bin wsolver -- --ignored --exact desktop::library::cash_build::generate --nocapture
//! Select an index row by id and pass its <id>.json Setup and <id>.sol bytes to Setup::restore.
//! For the 100 bb flops use desktop::library::cash_build::deep::generate instead.
//! Later streets are separate solves conditioned on the listed parent actions.

mod chart;
mod deep;

use super::Setup;
use crate::desktop::model::Study;
use chop_solver::cards::parse_card;
use serde_json::{Value, json};
use std::{env, fs, io::Write, path::Path, time::Instant};
use wsolver::{Stop, navigation::Method, postflop::sharing::Mode};

type Error = Box<dyn std::error::Error>;
const SLOT: usize = 2 << 20;

fn publish_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    let mut permissions = file.metadata()?.permissions();
    permissions.set_readonly(true);
    file.set_permissions(permissions)
}

#[test]
#[ignore = "offline Library build, requires WSOLVER_CASH_DIR and a dedicated solve budget"]
fn generate() -> Result<(), Error> {
    publish("hu20", hu20)
}

fn publish(name: &str, build: fn(&Path) -> Result<Value, Error>) -> Result<(), Error> {
    let dest = fs::canonicalize(env::var("WSOLVER_CASH_DIR")?)?;
    if fs::read_dir(&dest)?.next().is_some() {
        return Err("choose an empty output directory".into());
    }
    // Stage beside the destination. A failed solve leaves the empty directory usable.
    let stage = dest.with_file_name(format!(".{name}-{}", std::process::id()));
    fs::create_dir(&stage)?;
    fs::set_permissions(&stage, fs::metadata(&dest)?.permissions())?;
    let index = serde_json::to_vec_pretty(&build(&stage)?)?;
    assert!(index.len() <= 256 << 10);
    publish_file(&stage.join("index.json"), &index)?;
    fs::rename(stage, dest)?;
    Ok(())
}

fn hu20(stage: &Path) -> Result<Value, Error> {
    let (chart, openings) = chart::build()?;
    let chart = serde_json::to_vec(&chart)?;
    assert!(chart.len() <= SLOT);
    publish_file(&stage.join("hu20.json"), &chart)?;

    let mut rows = Vec::new();
    for chart::Opening {
        mut id,
        mut setup,
        source,
    } in openings
    {
        let mut study = save(stage, &mut rows, &id, &setup, source)?;
        let route: [(&[&str], &str); 2] = match id.as_str() {
            "raise-as7d2c" => [
                (&["bet:2.5", "call"], "4h"),
                (&["check", "bet:5", "call"], "Qh"),
            ],
            "limp-as7d2c" => [(&["check", "check"], "4h"), (&["bet:1", "call"], "Qd")],
            _ => continue,
        };
        for (actions, card) in route {
            let line: Vec<_> = actions.iter().map(|s| s.to_string()).collect();
            let source = json!({"parent":id, "line":line, "card":card});
            setup = setup.next_street(&study, &line, parse_card(card)?)?;
            setup.threads = if study.board.len() == 3 { "4" } else { "1" }.into();
            id.push_str(&format!("-{}", card.to_lowercase()));
            study = save(stage, &mut rows, &id, &setup, source)?;
        }
    }
    assert_eq!(rows.len(), 12);
    Ok(json!({
        "version":1, "collection":"hu20", "wsolver":env!("CARGO_PKG_VERSION"),
        "chart_bytes":chart.len(), "units":"bb", "postflop_seats":["BB","BTN"],
        "method":"Compact Stock", "storage":"physical f32", "items":rows,
    }))
}

fn save(
    dir: &Path,
    rows: &mut Vec<Value>,
    id: &str,
    setup: &Setup,
    source: Value,
) -> Result<Study, Error> {
    let input = dir.join(format!("{id}.json"));
    let snapshot = dir.join(format!("{id}.sol"));
    let bytes = serde_json::to_vec(setup)?;
    let live = setup.solve()?;
    if live.stopped != Stop::Target || live.gap > 0.1 {
        return Err(format!(
            "{id} missed target at {}% after {} rounds",
            live.gap, live.iterations
        )
        .into());
    }
    let data = setup.snapshot(&live.solved)?;
    assert!(bytes.len() + data.len() <= SLOT);
    publish_file(&input, &bytes)?;
    publish_file(&snapshot, &data)?;

    let start = Instant::now();
    let saved: Setup = serde_json::from_slice(&fs::read(input)?)?;
    let study = saved.restore(&fs::read(snapshot)?)?;
    let open = start.elapsed();
    assert!(saved == *setup && study.reopened && study.entry == 0);
    assert!(study.solved.compact_snapshot()? == data);
    assert!(
        serde_json::to_vec(study.solved.solution())? == serde_json::to_vec(live.solved.solution())?
    );
    let Method::Compact(info) = study.solved.method() else {
        unreachable!()
    };
    assert_eq!(info.storage, Mode::Physical);
    let p = info.progress;
    let mut hands = 0;
    for decision in &study.decisions {
        assert!(decision.line_probability > 0. && decision.missing_ev == 0.);
        assert!(!decision.hands.is_empty());
        hands += decision.hands.len();
    }
    println!(
        "{id}  {} rounds  {}%  gains {:?} bb  solve {} s  open {open:?}  {hands} priced hands",
        p.iterations, p.exploitability_pct, p.gain, p.seconds
    );
    let spot = study.solved.tree().spot();
    rows.push(json!({
        "id":id, "source":source, "board":setup.board, "pot":spot.pot, "stack":spot.stack,
        "threads":spot.threads, "estimated_bytes":info.estimated_bytes,
        "rounds":p.iterations, "stop":"target", "gap_pct":p.exploitability_pct, "gain":p.gain,
        "ev":p.ev, "setup_bytes":bytes.len(), "snapshot_bytes":data.len(),
    }));
    Ok(study)
}
