mod cfr_bench;
mod desktop;
pub mod history;
mod omaha_calls;
mod three_study;

use serde::{Serialize, de::DeserializeOwned};
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
};
use wsolver::{DEMO, MAX_INPUT_BYTES, estimate, from_json, preflop, solve, three};

fn usage() -> String {
    format!(
        "usage: wsolver demo | (solve|estimate|preflop|three) FILE
       wsolver three-study FILE [--estimate | --compare | --at NODE BOARD]
       wsolver three-study FILE --at NODE BOARD --versus METHOD
       wsolver three-study FILE --sizes NODE BOARD [--keep COUNT [--margin-bb AMOUNT]]
       wsolver three-study FILE --street NODE BOARD [--prices] [--hands SEAT RANGE]
       wsolver three-study FILE --runouts NODE BOARD [--turn CARD] [--hands SEAT RANGE]
       wsolver solve-compact FILE METHOD
       wsolver solve-frequency FILE METHOD ACTION PERCENT [--mirror]
       wsolver compare-cfr FILE [REPEATS] [--predictive|--long] [--frequency ACTION PERCENT [--mirror]]
       wsolver replay FILE
       wsolver analyze HISTORY REQUEST.json [--later METHOD [--versus METHOD] [--tight]]
       wsolver session HISTORY REQUESTS.json [--jobs 1-4]
       wsolver omaha-calls FILE
Try wsolver three-study examples/three-study.json for a three-way flop in big blinds.
Read an action's child node with --at NODE BOARD. Quote ordered cards, including the start.
Use --estimate before solving or --compare for nine independent measured profiles.
Try wsolver omaha-calls examples/omaha-calls.json for four-card Omaha river call values.
Enter the pot before the bet and the range after the bet. Both players cover the wager.
No rake or raises. Shares are fractions. A blocked hand has a null result.
For solve-compact and solve-frequency, use one of these exact method keys.
{keys}
Try wsolver solve-compact examples/river.json pcfr-plus
Try wsolver solve-frequency examples/river.json stock bet:10 50
Choose one exact opening action and a percentage from 0 to 100 across legal deals.
Hands can play differently. The reported gap respects this target. Start without locks.
The JSON includes private hands and strategies for the requested lines (default root).
Compare six Compact methods at a street start. Add --predictive for PCFR+, PDCFR+ and Half.
Use 1-6 repeats (1 by default) or 1-9 with --predictive. Multiple repeats add one warmup per method.
With --long, compare all ten including experimental WOP-CFR. Use 1-10 repeats and at least 501 rounds.
WOP-CFR trains for 500 rounds before averaging. A deadline before the first check has no gap.
Append --frequency ACTION PERCENT to compare one opening rate, as in solve-frequency.
Try wsolver compare-cfr examples/river.json 3 --long --frequency bet:10 50
After the percentage, add --mirror to use experimental mirror descent at the opening only.
Try wsolver solve-frequency examples/long-river.json stock bet:9 35 --mirror
Methods over the memory limit after base setup are marked memory_limit and skipped.
Use - for stdin. Try wsolver replay examples/replay.txt
For a local no-rake solve, run wsolver analyze examples/replay.txt examples/analyze.json
Append --later stock --versus dcfr-plus to compare the same move under two Compact updates.
Use keys above or wop-cfr (at least 501 rounds). Use --later all to price all ten in order.
Each run gets up to 15 seconds. The Native grade runs once.
Add --tight at the end to ask for a 0.001% gap in the later runs at the same round limit.
Read native for the original grade and later for average and best later play against each fixed opponent.
Try wsolver session examples/replay.txt examples/session.json for a ranked, no-rake report.
Session accepts 1-32 requests, up to 8 threads per solve and max_seconds up to 120 (default 30).
Keep the requests for the ranges. Only the first replayable copy and first request per choice count.
Use zero-based hand_index and decision_index from replay, with explicit street-start ranges.
Replay, analyze and session accept FILE.ohh (Open Hand History 1.4.9 USD NL Holdem cash).
Use 2-10 dealt seats, an occupied button, full blinds, one board and one pot.
Separate wrapped hands with a blank line. Only postflop streets starting heads-up can be graded.
OHH also accepts all-ins after a larger table starts a street with two players who
have chips left and equal prior contributions. Grading an all-in requires two dealt players.
PokerStars and PokerCraft require two dealt seats for all-ins.
OHH raises are debits. Network, site and exact game number identify each hand.
Replay accepts a subset of English USD no-limit Hold'em cash hands (UTF-8, up to 1 MiB).
Headers start with 'PokerStars Hand #' or, for PokerCraft, 'Poker Hand #HD' or 'Poker Hand #RC'.
PokerCraft allows rake. Jackpot, Bingo, Fortune and Tax must be absent or zero.
ACR cash starts with 'Hand #123 - Holdem(No Limit) - ' and uses UTC. IDs keep the ACR prefix.
ACR uses the OHH all-in limits above. Raises show the debit. Use one board and one pot.
Total pot in the ACR summary is net. Add rake and JP Fee for the gross pot reported in cents.
Exclude cashouts, tournaments and side pots. Include the summary. Try wsolver replay examples/pokercraft.txt
Check each JSON record's status for errors.
Try wsolver replay examples/all-in.txt. Wagers above the effective stack cannot be graded.
Hand amounts are in cents. Review lists observed heads-up postflop decisions in big blinds
and explains omissions. Replay does not infer ranges or grade play.",
        keys = cfr_bench::keys()
    )
}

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

fn history_text(path: &str) -> Result<String, String> {
    let input = read_input(path)?;
    if input.len() > MAX_INPUT_BYTES {
        return Err("history exceeds 1 MiB".into());
    }
    String::from_utf8(input).map_err(|e| e.utf8_error().to_string())
}

fn is_ohh(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ohh"))
}

fn read_history(path: &str) -> Result<Vec<history::Record>, String> {
    let text = history_text(path)?;
    Ok(if is_ohh(path) {
        history::ohh::heads_up_finish_records(&text)
    } else {
        history::replay(&text)
    })
}

fn run(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let text = match args {
        [cmd] if cmd == "demo" => {
            serde_json::to_string_pretty(&solve(from_json(DEMO.as_bytes())?)?)
                .map_err(|e| e.to_string())
        }
        [cmd] if cmd == "--help" || cmd == "-h" => Ok(usage()),
        [cmd, file, request, options @ ..] if cmd == "session" || cmd == "analyze" => {
            if file == "-" && request == "-" {
                return Err("only one input can use stdin".into());
            }
            let input = read_input(request)?;
            if cmd == "session" {
                let jobs = match options {
                    [] => 1,
                    [flag, count] if flag == "--jobs" => count
                        .parse::<usize>()
                        .map_err(|_| "session jobs must be between 1 and 4")?,
                    _ => return Err("expected session HISTORY REQUESTS.json [--jobs 1-4]".into()),
                };
                let session = history::batch::Session::from_json(&input)?;
                let records = read_history(file)?;
                let report = session.analyze_with_jobs(&records, jobs, |_| false)?;
                serde_json::to_string(&report).map_err(|e| e.to_string())
            } else {
                use history::analysis::later::report;
                let plan = report::parse(options)?;
                let request: history::analysis::Request = from_json(&input)?;
                let records = read_history(file)?;
                let result = request.analyze(&records)?;
                report::encode(&result, plan)
            }
        }
        [cmd, path, method] if cmd == "solve-compact" => {
            return cfr_bench::solve(path, method, None, out);
        }
        [cmd, path, method, options @ ..] if cmd == "solve-frequency" => {
            return cfr_bench::solve(path, method, Some(cfr_bench::opening(options)?), out);
        }
        [cmd, path, options @ ..] if cmd == "compare-cfr" => cfr_bench::compare(path, options),
        [cmd, path, args @ ..] if cmd == "three-study" => three_study::run(path, args),
        [cmd, path] => match cmd.as_str() {
            "solve" => run_file(path, solve),
            "estimate" => run_file(path, estimate),
            "preflop" => run_file(path, preflop),
            "three" => run_file(path, three),
            "omaha-calls" => return omaha_calls::export(path, out),
            "replay" if is_ohh(path) => {
                serde_json::to_string(&history::ohh::replay(&history_text(path)?))
                    .map_err(|e| e.to_string())
            }
            "replay" => serde_json::to_string(&history::replay(&history_text(path)?))
                .map_err(|e| e.to_string()),
            _ => Err(usage()),
        },
        _ => Err(usage()),
    }?;
    out.write_all(text.as_bytes()).map_err(|e| e.to_string())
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
    let mut out = io::BufWriter::new(io::stdout().lock());
    match run(&args, &mut out).and_then(|()| {
        writeln!(out)
            .and_then(|()| out.flush())
            .map_err(|e| e.to_string())
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("wsolver: {e}");
            ExitCode::FAILURE
        }
    }
}
