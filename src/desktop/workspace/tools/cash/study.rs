use super::{
    results::Comparison,
    solve::{Options, Run},
};
use crate::desktop::model::{Compact, Setup, Storage, display_chips, menus::Menus};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::{
    navigation::{Kind, Tree},
    postflop::{Trainer, sharing::Mode},
    river::{Rake, RakedProgress},
};

#[derive(Clone)]
pub(super) struct StudyDraft {
    pub source: &'static str,
    pub setup: Setup,
    pub method: Compact,
    pub options: Options,
    pub memory: String,
}

pub(super) struct Line {
    pub path: String,
    pub paid: f32,
}

impl Line {
    fn all(tree: &Tree) -> Result<Vec<Self>, String> {
        let mut lines = Vec::new();
        for node in tree.decisions() {
            let mut path = Vec::new();
            let mut paid = 0.;
            for (i, key) in node.line.iter().enumerate() {
                let parent = tree.decision(&node.line[..i])?;
                let a = parent.choice(key)?.action;
                if parent.player == node.player {
                    paid = a.amount;
                }
                let seat = ["OOP", "IP"][parent.player];
                let n = display_chips(a.amount);
                let step = match a.kind {
                    Kind::Bet => format!("bet {n}"),
                    Kind::Raise => format!("raise to {n}"),
                    Kind::AllIn => format!("all-in to {n}"),
                    Kind::Check => "check".into(),
                    _ => return Err("Line ends before that decision.".into()),
                };
                path.push(format!("{seat} {step}"));
            }
            lines.push(Self {
                path: path.join(" › "),
                paid,
            });
        }
        Ok(lines)
    }
}

pub(super) struct Stats {
    pub lines: Vec<Line>,
    pub learned: usize,
    pub estimate: usize,
    pub mode: Mode,
}

impl Default for StudyDraft {
    fn default() -> Self {
        Self::example("Turn")
    }
}

impl StudyDraft {
    pub fn example(street: &'static str) -> Self {
        let mut setup = Setup {
            board: "Qs 9h 4d 2c".into(),
            oop: "AQs,99:0.5,JTs".into(),
            ip: "KQs,AA,87s".into(),
            pot: "10".into(),
            stack: "30".into(),
            bets: "50".into(),
            threads: "2".into(),
            ..Setup::default()
        };
        match street {
            "Turn" => {
                let mut menus = Menus::new(1, "50");
                for seat in menus.streets[1].iter_mut().flatten() {
                    seat.raises = "50%".into();
                }
                setup.menus = Some(Box::new(menus));
            }
            "Flop" => {
                setup.board = "Ks 7d 2c".into();
                setup.oop = "7s7h,6h5h".into();
                setup.ip = "AhKh".into();
                setup.stack = "10".into();
                setup.bets = "100".into();
            }
            _ => {
                setup.board = "Ah Ad Ac As Kh".into();
                setup.oop = "QhQd".into();
                setup.ip = "TcTd".into();
                let mut menus = Menus::new(2, "100");
                menus.streets[2].as_mut().unwrap()[1].bets.clear();
                setup.menus = Some(Box::new(menus));
            }
        }
        Self::new(street, setup)
    }

    pub fn copy(study: &Setup) -> Result<Self, String> {
        study.check_size()?;
        if study.limits.storage != Storage::F32 {
            return Err("Choose f32 storage in Study, then copy again.".into());
        }
        let cards = study.cards()?;
        if [&study.pot, &study.stack, &study.target]
            .iter()
            .any(|text| text.len() > 48)
        {
            return Err("Shorten the pot, stack and target fields in Study.".into());
        }
        let mut setup = study.clone();
        setup.board = cards
            .into_iter()
            .map(chop_solver::cards::card_name)
            .collect::<Vec<_>>()
            .join(" ");
        setup.line.clear();
        Ok(Self::new("Study copy", setup))
    }

    fn new(source: &'static str, setup: Setup) -> Self {
        Self {
            source,
            method: setup.limits.compact.unwrap_or(Compact::Stock),
            options: Options::new(setup.limits.max_iterations, setup.target.clone()),
            memory: setup.limits.max_memory_mb.to_string(),
            setup,
        }
    }

    pub fn compare(
        &self,
        cancel: &AtomicBool,
        notify: impl Fn(&'static str, RakedProgress),
    ) -> Result<Comparison, String> {
        let tree = self.setup.study_tree()?;
        let mut spot = tree.spot().clone();
        let (rake, rule) = self.options.configure(&mut spot)?;
        spot.max_memory_mb = self
            .memory
            .trim()
            .parse()
            .ok()
            .filter(|n| (1..=wsolver::MAX_SOLVE_MIB).contains(n))
            .ok_or_else(|| {
                format!(
                    "Choose a memory limit of 1 to {} MiB.",
                    wsolver::MAX_SOLVE_MIB
                )
            })?;
        let method = self.method.schedule();
        let run = |phase, fee| -> Result<_, String> {
            if cancel.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let trainer = if self.setup.limits.isomorphism {
                Trainer::with_suit_sharing(spot.clone(), cancel)
            } else {
                Trainer::new(spot.clone(), cancel)
            }?;
            // The first report lives through the second solve. Reserve half
            // the two-snapshot allowance, including half its scratch.
            let retained =
                (trainer.estimated_bytes_with_reports() - trainer.estimated_bytes()).div_ceil(2);
            let estimate = trainer
                .estimated_bytes_for(method, true)
                .saturating_add(retained);
            if estimate > spot.max_memory_mb << 20 {
                return Err(format!(
                    "Allow at least {} MiB for both reports and one solver, or narrow the ranges.",
                    estimate.div_ceil(1 << 20)
                ));
            }
            let learned = trainer.payload_bytes()
                + (trainer.estimated_bytes_for(method, false) - trainer.estimated_bytes());
            let mode = trainer.storage_mode();
            let report =
                trainer.run_raked_with_reports(fee, method, cancel, |p| notify(phase, p))?;
            Ok((
                Run {
                    score: report.outcome.progress,
                    stop: report.outcome.stopped,
                    nodes: report.nodes,
                },
                learned,
                estimate,
                mode,
            ))
        };
        let (plain, learned, estimate, mode) = run("No rake", Rake::default())?;
        let (paid, ..) = run("With rake", rake)?;
        let mut comparison = Comparison::new([plain, paid], rule)?;
        comparison.compact = Some(Stats {
            lines: Line::all(&tree)?,
            learned,
            estimate,
            mode,
        });
        Ok(comparison)
    }
}
