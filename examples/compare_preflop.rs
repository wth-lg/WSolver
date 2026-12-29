//! Run `cargo run --release --locked --example compare_preflop`.
//! Append `-- --by-class` for the Defend BB fit and seed 42 seat breakdown.
//! Small fixed menus, no limps, re-raises, rake or betting after preflop.
//! The heads-up comparison integrates the whole game. The six-seat
//! comparison measures one candidate deviation per seat on fresh deals.
//! Use the same response search for both profiles in a run, so only the
//! training method changes. A small shift across seeds measures stability.
use chop_solver::equity::{BOARDS, COMBOS, equities};
use std::{sync::atomic::AtomicBool, time::Instant};
use wsolver::table::{
    Action::{Call, Fold, RaiseTo},
    Game, Menu, Tree,
    sampled::{self, Report, evaluate},
};

// Per-combination probabilities in native ID order. Include the stored
// default strategy when a policy never saw positive opponent reach.
fn frequencies(p: &Report, node: usize, action: wsolver::table::Action) -> Vec<f64> {
    let d = p.decisions.iter().find(|d| d.node == node).unwrap();
    let index = d.actions.iter().position(|&a| a == action).unwrap();
    let mut values = vec![0.; COMBOS];
    for h in &d.hands {
        values[h.combo as usize] = h.strategy[index];
    }
    values
}

// Net big blinds for the button. Each player's best reply knows their
// own hand but cannot see the other cards. Sum before choosing an action.
fn heads_up_gain(open: &[f64], call: &[f64]) -> f64 {
    let table = equities();
    let mut button = 0.;
    let mut blind = vec![[0.; 2]; COMBOS];
    let mut count = 0;
    for (i, &raise) in open.iter().enumerate() {
        let mut fold = 0f64;
        let mut play = 0.;
        for (j, &defend) in call.iter().enumerate() {
            let Some(wins) = table.wins(i, j) else {
                continue;
            };
            let losses = table.wins(j, i).unwrap();
            let net = 2.5 * (f64::from(wins) - f64::from(losses)) / f64::from(BOARDS);
            count += 1;
            fold -= 0.5;
            play += (1. - defend) + defend * net;
            let give_up = -0.5 * (1. - raise);
            blind[j][0] += give_up + raise;
            blind[j][1] += give_up + raise * net;
        }
        button += fold.max(play);
    }
    assert_eq!(count, COMBOS * 1225);
    let response: f64 = blind.into_iter().map(|[f, c]| f.min(c)).sum();
    (button - response) / (2. * count as f64)
}

struct Run {
    ms: f64,
    calls: Vec<f64>,
    gain: f64,
}

fn measure(tree: &Tree, seats: usize, seed: u64, shared: bool, by_class: bool) -> Run {
    let cancel = AtomicBool::new(false);
    let options = sampled::Options {
        seed,
        batches: 15,
        batch_size: 32768,
        threads: 4,
        ..Default::default()
    };
    let train = if shared {
        sampled::solve_symmetric
    } else {
        sampled::solve_uniform
    };
    let start = Instant::now();
    let p = train(tree, options, &cancel).unwrap().unwrap();
    let ms = start.elapsed().as_secs_f64() * 1000.;
    assert_eq!(p.proposals, 0..491520);
    let line = if seats == 2 {
        vec![(0, RaiseTo(5))]
    } else {
        vec![(0, Fold), (1, Fold), (2, Fold), (3, RaiseTo(5)), (4, Fold)]
    };
    let node = tree.replay(&line).unwrap().index();
    let calls = frequencies(&p, node, Call);
    let gain = if seats == 2 {
        let open = frequencies(&p, tree.root().index(), RaiseTo(5));
        heads_up_gain(&open, &calls)
    } else {
        let fit = evaluate::Options {
            fit: 131072,
            test: 262144,
            ..Default::default()
        };
        let result = if by_class {
            p.evaluate_by_class(tree, fit, &cancel)
        } else {
            p.evaluate(tree, fit, &cancel)
        }
        .unwrap()
        .unwrap();
        assert_eq!(result.fit.proposals, 491520..622592);
        assert_eq!(result.test.proposals, 622592..884736);
        let scores = result.seats.unwrap();
        if by_class && seed == 42 {
            let method = if shared { "shared" } else { "separate" };
            println!(
                "Seed 42, {method} suits. All amounts in bb per deal. Paired SE covers test deals only."
            );
            for (name, s) in ["UTG", "HJ", "CO", "BTN", "SB", "BB"].iter().zip(&scores) {
                println!(
                    "{name:3} trained {:+.7} new {:+.7} change {:+.7} paired SE {:.7}",
                    s.baseline.ticks / 2.,
                    s.deviation.ticks / 2.,
                    s.change.ticks / 2.,
                    s.change.standard_error.unwrap() / 2.
                );
            }
        }
        scores.iter().map(|s| s.change.ticks).sum::<f64>() / (seats as f64 * 2.)
    };
    Run { ms, calls, gain }
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let by_class = match args.next() {
        None => false,
        Some(arg) if arg == "--by-class" && args.next().is_none() => true,
        _ => {
            eprintln!(
                "Usage: cargo run --release --locked --example compare_preflop [-- --by-class]"
            );
            std::process::exit(2)
        }
    };
    for seats in [2, 6] {
        let game = Game {
            stacks: vec![200; seats],
            button: if seats == 2 { 0 } else { 3 },
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: vec![Menu {
                to: vec![5],
                all_in: false,
            }],
            allow_limps: false,
        };
        let tree = Tree::new(&game, 2048).unwrap();
        println!("{seats} seats. 491520 training deals per run. Mean gain per player in bb.");
        if seats == 2 {
            assert_eq!(tree.node_count(), 5);
            assert!(tree.root().choices().map(|(a, _)| a).eq([Fold, RaiseTo(5)]));
            let bb = tree.replay(&[(0, RaiseTo(5))]).unwrap();
            assert!(bb.choices().map(|(a, _)| a).eq([Fold, Call]));
            println!("Exact best replies across every compatible pair and board.");
        } else {
            let method = if by_class {
                "starting class"
            } else {
                "exact hand"
            };
            println!(
                "One deviation per seat, fitted by {method} on 131072 deals and scored on 262144 more."
            );
            println!(
                "A loss means this candidate did worse. It places no upper bound on the best possible gain."
            );
        }
        let mut runs = [Vec::new(), Vec::new()];
        let names = ["separate", "shared"];
        for seed in 41..=49 {
            let first = seed as usize % 2;
            for mode in [first, 1 - first] {
                let r = measure(&tree, seats, seed, mode == 1, by_class);
                // Omit one warm-up run per method.
                if seed == 41 {
                    continue;
                }
                println!(
                    "seed {seed} {:8} {:8.2} ms  {:+.7} bb",
                    names[mode], r.ms, r.gain
                );
                runs[mode].push(r);
            }
        }
        let changes = runs[0]
            .iter()
            .zip(&runs[1])
            .map(|(a, b)| b.gain - a.gain)
            .collect::<Vec<_>>();
        let n = changes.len() as f64;
        let avg = changes.iter().sum::<f64>() / n;
        let se = (changes.iter().map(|d| (d - avg).powi(2)).sum::<f64>() / (n * (n - 1.))).sqrt();
        println!("Shared minus separate gain {avg:+.7} bb, paired SE across seeds {se:.7} bb.");
        println!(
            "Median training time, mean gain and mean absolute shift in big blind call frequency across all seed pairs and physical hands."
        );
        for (name, sample) in names.iter().zip(runs) {
            let mut times = sample.iter().map(|r| r.ms).collect::<Vec<_>>();
            times.sort_by(f64::total_cmp);
            let m = times.len() / 2;
            let median = 0.5 * (times[m - 1] + times[m]);
            let gain = sample.iter().map(|r| r.gain).sum::<f64>() / sample.len() as f64;
            let mut shift = 0.;
            let mut count = 0;
            for (i, run) in sample.iter().enumerate() {
                for prior in &sample[..i] {
                    for (a, b) in run.calls.iter().zip(&prior.calls) {
                        shift += (a - b).abs();
                        count += 1;
                    }
                }
            }
            let pp = 100. * shift / f64::from(count);
            println!("{name:8} {median:8.2} ms  {gain:+.7} bb   {pp:.2} percentage points");
        }
    }
}
