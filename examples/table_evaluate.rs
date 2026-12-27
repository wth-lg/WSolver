//! Run `cargo run --release --locked --example table_evaluate`.
use chop_solver::{cards::card_name, equity::combo_cards};
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Game, Menu, Tree,
    sampled::{self, evaluate},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cancel = AtomicBool::new(false);
    println!(
        "Net ticks from starting stacks. Each candidate changes one seat against the original opponents."
    );
    println!(
        "Paired standard errors cover test deals only. A fitted change can lose ticks on new deals."
    );
    for toy in [true, false] {
        let shove = Menu {
            to: vec![],
            all_in: true,
        };
        let game = Game {
            stacks: if toy { vec![10, 10] } else { vec![11, 16, 21] },
            button: 0,
            small_blind: 1,
            big_blind: 2,
            ante: u32::from(!toy),
            raises: if toy {
                vec![shove]
            } else {
                vec![
                    Menu {
                        to: vec![5],
                        all_in: true,
                    },
                    shove,
                ]
            },
            allow_limps: !toy,
        };
        let ranges: &[&str] = if toy {
            &["AcAh,7c2d", "KcKs"]
        } else {
            &["66+,A9+,KTs+,76s:0.5"; 3]
        };
        let tree = Tree::new(&game, 4096)?;
        let training = sampled::Options {
            seed: 42,
            batches: if toy { 1000 } else { 100 },
            ..Default::default()
        };
        let report = sampled::solve(&tree, ranges, training, &cancel)?.ok_or("Cancelled")?;
        let options = evaluate::Options {
            fit: if toy { 65_536 } else { 8192 },
            test: if toy { 524_288 } else { 65_536 },
            ..Default::default()
        };
        let result = report
            .evaluate(&tree, options, &cancel)?
            .ok_or("Cancelled")?;
        println!(
            "\nStacks {:?}, ante {}, seed {}",
            game.stacks, game.ante, result.seed
        );
        println!(
            "Train {:?} accepted {}, fit {:?} accepted {}, test {:?} accepted {}",
            report.proposals,
            report.accepted,
            result.fit.proposals,
            result.fit.accepted,
            result.test.proposals,
            result.test.accepted
        );
        let untrained = result
            .choices
            .iter()
            .filter(|c| c.training.counterfactual == 0)
            .count();
        let retained = result.choices.iter().filter(|c| c.action.is_none()).count();
        println!(
            "{} hands across decisions, {untrained} uniform training fallbacks, {retained} kept the baseline for lack of fit data",
            result.choices.len()
        );
        if toy {
            for c in &result.choices {
                let [a, b] = combo_cards(c.combo as usize).map(card_name);
                let mix = &report.hand(c.node, c.combo).unwrap().strategy;
                let action = c
                    .action
                    .map_or_else(|| "keep mix".to_string(), |x| format!("{x:?}"));
                let other = if c.actor == 0 { "shove" } else { "call" };
                println!(
                    "Seat {} {a}{b} baseline fold {:.6}, {other} {:.6}, fit {action} from {} deals",
                    c.actor, mix[0], mix[1], c.fit_samples
                );
            }
        }
        let seats = result.seats.ok_or("No accepted deals for fit or test")?;
        for (seat, s) in seats.iter().enumerate() {
            let se = s
                .change
                .standard_error
                .map(|x| format!("{x:.6}"))
                .unwrap_or_else(|| "unavailable".into());
            println!(
                "Seat {seat} held-out baseline {:+.6}, candidate {:+.6}, paired change {:+.6}, standard error {se}",
                s.baseline.ticks, s.deviation.ticks, s.change.ticks
            );
        }
    }
    Ok(())
}
