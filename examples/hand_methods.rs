//! Compare every available action on the first three sample decisions.
//! cargo build --release --locked
//! cargo run --release --locked --example hand_methods -- target/release/wsolver
use serde::Deserialize;
use serde_json::Value;
use std::{
    env,
    fmt::Write,
    path::Path,
    process::{Command, Stdio},
};
use wsolver::postflop::update::METHODS;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
struct Run {
    method_key: String,
    status: String,
    stopped: String,
    iterations: u32,
    averaged_rounds: u32,
    target_exploitability: f64,
    exploitability_pct: f64,
    joint_probability: f64,
    estimated_bytes: usize,
    wall_seconds: f64,
    observed_index: usize,
    actions: Vec<Move>,
}

#[derive(Deserialize)]
struct Move {
    kind: String,
    to_bb: f64,
    probability: f64,
    values: Prices,
}

#[derive(Deserialize)]
struct Prices {
    average_ev_bb: f64,
    average_loss_bb: f64,
    best_later_ev_bb: f64,
    best_later_loss_bb: f64,
}

fn analyze(exe: &Path, request: &Value, tight: bool) -> Result<Value> {
    let history = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/replay.txt");
    let mut cmd = Command::new(exe);
    cmd.arg("analyze")
        .arg(history)
        .args(["-", "--later", "all"]);
    if tight {
        cmd.arg("--tight");
    }
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let sent = serde_json::to_writer(child.stdin.take().unwrap(), request);
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err(format!("analyze failed with {}", out.status).into());
    }
    sent?;
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn append(csv: &mut String, case: &str, report: &Value) -> Result<()> {
    let native = &report["native"];
    let menu = native["actions"].as_array().ok_or("missing graded menu")?;
    let rows = report["later"].as_array().ok_or("missing comparisons")?;
    let methods = METHODS.iter().map(|m| m.2).chain(["wop-cfr"]);
    if rows.len() != methods.clone().count() {
        return Err("incomplete method list".into());
    }
    for (key, row) in methods.zip(rows) {
        if let Some(reason) = row["reason"].as_str() {
            return Err(format!("{case} {key} unavailable. {reason}").into());
        }
        let run: Run = serde_json::from_value(row.clone())?;
        if key != run.method_key
            || menu.len() != run.actions.len()
            || native["observed_index"] != run.observed_index
        {
            return Err(format!("unexpected method or menu for {case} {key}").into());
        }
        for (i, (a, b)) in run.actions.iter().zip(menu).enumerate() {
            if b["kind"] != a.kind || b["to_bb"].as_f64() != Some(a.to_bb) {
                return Err(format!("mismatched wager for {case} {key}").into());
            }
            let v = &a.values;
            writeln!(
                csv,
                "{case},{key},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                run.target_exploitability,
                run.status,
                run.stopped,
                run.iterations,
                run.averaged_rounds,
                run.exploitability_pct,
                run.joint_probability,
                run.estimated_bytes,
                run.wall_seconds,
                a.kind,
                a.to_bb,
                i == run.observed_index,
                a.probability,
                v.average_ev_bb,
                v.average_loss_bb,
                v.best_later_ev_bb,
                v.best_later_loss_bb
            )?;
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [exe] = args.as_slice() else {
        return Err("pass the path to the release wsolver executable".into());
    };
    let session: Value = serde_json::from_str(include_str!("session.json"))?;
    let mut csv = String::from(
        "sample,method,target_pct,status,stopped,iterations,averaged_rounds,gap_pct,joint_probability,estimated_bytes,wall_seconds,action,to_bb,recorded,probability,average_ev_bb,average_loss_bb,best_later_ev_bb,best_later_loss_bb\n",
    );
    for (i, case) in ["turn", "bet", "fold"].into_iter().enumerate() {
        let request = &session["requests"][i];
        let original = analyze(Path::new(exe), request, false)?;
        let tight = analyze(Path::new(exe), request, true)?;
        if original["native"]["status"] != "graded" || original["native"] != tight["native"] {
            return Err(format!("missing or changed Native grade for {case}").into());
        }
        append(&mut csv, case, &original)?;
        append(&mut csv, case, &tight)?;
    }
    print!("{csv}");
    Ok(())
}
