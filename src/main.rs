mod desktop;

use serde::{Serialize, de::DeserializeOwned};
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
};
use wsolver::{DEMO, MAX_INPUT_BYTES, estimate, from_json, preflop, solve, three};

const USAGE: &str = "usage: wsolver demo | (solve|estimate|preflop|three) FILE\nUse - for stdin.";

fn run_file<T: DeserializeOwned, U: Serialize>(
    path: &str,
    job: fn(T) -> Result<U, String>,
) -> Result<String, String> {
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
    let result = job(from_json(&input)?)?;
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
