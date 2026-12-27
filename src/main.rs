mod desktop;
pub mod history;

use serde::{Serialize, de::DeserializeOwned};
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
};
use wsolver::{DEMO, MAX_INPUT_BYTES, estimate, from_json, preflop, solve, three};

const USAGE: &str = "usage: wsolver demo | (solve|estimate|preflop|three) FILE
       wsolver replay FILE
Use - for stdin. Try wsolver replay examples/replay.txt
Replay reads English PokerStars USD no-limit Hold'em cash hands (UTF-8, up to 1 MiB).
Check each JSON record's status for errors. All-ins are unsupported.
Hand amounts are in cents. Review lists observed heads-up postflop decisions in big blinds
and explains omissions. Replay does not infer ranges or grade play.";

fn read_input(path: &str) -> Result<Vec<u8>, String> {
    let reader: Box<dyn Read> = if path == "-" {
        Box::new(io::stdin().lock())
    } else {
        Box::new(File::open(path).map_err(|e| format!("{path}: {e}"))?)
    };
    let mut input = Vec::new();
    reader
        .take(MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut input)
        .map_err(|e| format!("{path}: {e}"))?;
    Ok(input)
}

fn run_file<T: DeserializeOwned, U: Serialize>(
    path: &str,
    job: fn(T) -> Result<U, String>,
) -> Result<String, String> {
    let result = job(from_json(&read_input(path)?)?)?;
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

fn run(args: &[String]) -> Result<String, String> {
    match args {
        [cmd] if cmd == "demo" => {
            serde_json::to_string_pretty(&solve(from_json(DEMO.as_bytes())?)?)
                .map_err(|e| e.to_string())
        }
        [cmd] if cmd == "--help" || cmd == "-h" => Ok(USAGE.into()),
        [cmd, path] => match cmd.as_str() {
            "solve" => run_file(path, solve),
            "estimate" => run_file(path, estimate),
            "preflop" => run_file(path, preflop),
            "three" => run_file(path, three),
            "replay" => {
                let input = read_input(path)?;
                if input.len() > MAX_INPUT_BYTES {
                    return Err("history exceeds 1 MiB".into());
                }
                let text = std::str::from_utf8(&input).map_err(|e| e.to_string())?;
                serde_json::to_string(&history::replay(text)).map_err(|e| e.to_string())
            }
            _ => Err(USAGE.into()),
        },
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() {
        return match desktop::launch() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("WSolver: {error}");
                ExitCode::FAILURE
            }
        };
    }
    match run(&args).and_then(|s| writeln!(io::stdout().lock(), "{s}").map_err(|e| e.to_string())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("wsolver: {e}");
            ExitCode::FAILURE
        }
    }
}
