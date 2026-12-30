//! Time the complete session command, including CLI startup and writing JSON.
//! See docs/session-speed.md for the public samples and the measured Mac runs.
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

const TURN: &str = "2h 2s 2c 2d 4d 4h 4s 4c 5c 5d 5h 5s 6s 6c 6d 6h";
const RIVER: &str = "Qs Qh Qd Qc As Ah Ad Ac Ks Kh Kd Kc Js Jh Jd Jc";
const SMALL: [&str; 2] = ["88,77,66,55", "Q8s,KJs,AJs"];
const LARGE: [&str; 2] = [
    "AA,KK,QQ,JJ,TT,99,88,77,66,55,44,33,22,AK,AQ,AJ,AT,A9s,A8s,A7s,A6s,A5s,A4s,A3s,A2s,KQ,KJ,KT,K9s,K8s,QJ,QT,Q9s,Q8s,JT,J9s,J8s,T9s,T8s,98s,87s,76s,65s,54s",
    "99+,AK,AQ,AJ,AT,A9s,A8s,A7s,A6s,A5s,A4s,A3s,A2s,KQ,KJ,KT,K9s,K8s,QJ,QT,Q9s,Q8s,JT,J9s,J8s,T9s,T8s,98s,87s,76s,65s,54s,44,33,22",
];
const CASES: [&str; 4] = ["river", "turn", "mixed", "starter"];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn make_inputs(dir: &Path) -> Result<()> {
    fs::create_dir(dir)?;
    let source = include_str!("replay.txt");
    let hand = source.trim().rsplit("\n\n").next().unwrap();
    let hands = TURN
        .split_whitespace()
        .zip(RIVER.split_whitespace())
        .enumerate()
        .map(|(i, (turn, river))| {
            hand.replace("#103:", &format!("#{}:", i + 801))
                .replace("Qs", river)
                .replace("2h", turn)
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    fs::write(dir.join("hands.txt"), hands + "\n")?;
    fs::write(dir.join("sample.txt"), source)?;
    fs::write(dir.join("starter.json"), include_str!("session.json"))?;
    for (case, indices, count) in [
        ("river", &[3, 4][..], 16),
        ("turn", &[2][..], 16),
        ("mixed", &[2, 4][..], 4),
    ] {
        let mut requests = Vec::new();
        for h in 0..count {
            for &index in indices {
                let [oop, ip] = if case == "turn" || (index == 4 && h % 4 == 0) {
                    SMALL
                } else {
                    LARGE
                };
                requests.push(json!({
                    "hand_index": h, "decision_index": index,
                    "assumptions": {"oop_range": oop, "ip_range": ip, "target_exploitability": 0.1, "threads": 1}
                }));
            }
        }
        let input = json!({"max_seconds": 120, "requests": requests});
        fs::write(
            dir.join(format!("{case}.json")),
            serde_json::to_vec_pretty(&input)?,
        )?;
    }
    Ok(())
}

// On macOS, time(1) reports the child's peak RSS in bytes and swap count.
// On other systems leave these columns empty and still compare the reports.
fn run(
    dir: &Path,
    case: &str,
    exe: &Path,
    jobs: usize,
    round: usize,
    control: &mut Option<Value>,
) -> Result<()> {
    let mut cmd = if cfg!(target_os = "macos") {
        let mut cmd = Command::new("/usr/bin/time");
        cmd.arg("-l").arg(exe);
        cmd
    } else {
        Command::new(exe)
    };
    let history = if case == "starter" {
        "sample.txt"
    } else {
        "hands.txt"
    };
    cmd.arg("session")
        .arg(dir.join(history))
        .arg(dir.join(format!("{case}.json")));
    let mode = if jobs == 0 {
        "baseline".to_string()
    } else {
        cmd.arg("--jobs").arg(jobs.to_string());
        jobs.to_string()
    };
    let start = Instant::now();
    let output = cmd.output()?;
    let ms = start.elapsed().as_secs_f64() * 1000.;
    let stats = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(format!("{case} {mode} failed. {stats}").into());
    }
    let mut report: Value = serde_json::from_slice(&output.stdout)?;
    let reservation = report
        .as_object_mut()
        .ok_or("missing report")?
        .remove("parallel");
    let (peak, workers) = if jobs > 1 {
        let res = reservation.ok_or("missing reservations")?;
        let peak = res["peak_jobs"].as_u64().ok_or("missing peak")?;
        let workers = res["peak_workers"].as_u64().ok_or("missing workers")?;
        if res["requested_jobs"] != jobs
            || peak == 0
            || peak > jobs as u64
            || workers < peak
            || workers > 8
            || res["peak_estimated_mib"]
                .as_f64()
                .ok_or("missing estimate")?
                > 1024.
        {
            return Err(format!("unexpected reservation {res}").into());
        }
        (peak, workers)
    } else {
        if reservation.is_some() {
            return Err("unexpected serial reservation".into());
        }
        (1, 1)
    };
    let grades = match case {
        "river" => 32,
        "turn" => 16,
        "mixed" => 8,
        _ => 3,
    };
    if report["counts"]["graded"] != grades {
        return Err(format!("{case} did not finish all {grades} expected grades").into());
    }
    if &report != control.get_or_insert_with(|| report.clone()) {
        return Err(format!("{case} {mode} report differs from the first warmup").into());
    }
    if round != 0 {
        let metric = |name: &str| -> Result<&str> {
            if !cfg!(target_os = "macos") {
                return Ok("");
            }
            stats
                .lines()
                .find(|line| line.contains(name))
                .and_then(|line| line.split_whitespace().next())
                .ok_or_else(|| format!("missing {name} in time output").into())
        };
        let rss = metric("maximum resident")?;
        let swaps = metric("swaps")?;
        let loss = &report["total_ev_loss_bb"];
        println!("{case},{round},{mode},{ms:.3},{rss},{swaps},{grades},{loss},{peak},{workers}");
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    if !(2..=3).contains(&args.len()) {
        return Err("usage: session_speed CURRENT_CLI NEW_DIRECTORY [BASELINE_CLI]".into());
    }
    let dir = &args[1];
    let mut modes: Vec<_> = (1..=4).map(|jobs| (jobs, &args[0])).collect();
    if let Some(old) = args.get(2) {
        modes.insert(0, (0, old));
    }
    make_inputs(dir)?;
    let mut controls = [const { None }; 4];
    for (case, control) in CASES.into_iter().zip(&mut controls) {
        for &(jobs, exe) in &modes {
            run(dir, case, exe, jobs, 0, control)?;
        }
    }
    println!(
        "case,round,mode,wall_ms,max_rss_bytes,swaps,grades,ev_loss_bb,peak_jobs,peak_workers"
    );
    for lap in 0..5 {
        for offset in 0..CASES.len() {
            let i = (lap + offset) % CASES.len();
            for k in 0..modes.len() {
                let (jobs, exe) = modes[(k + lap + i) % modes.len()];
                run(dir, CASES[i], exe, jobs, lap + 1, &mut controls[i])?;
            }
        }
    }
    Ok(())
}
