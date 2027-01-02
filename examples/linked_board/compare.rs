//! Reproduce a group of matched fits and independent price checks.
#[path = "compare/history.rs"]
mod history;
use super::{
    Algorithm::{self, Base, Hs15, Hs30, Stock},
    Call, Check, Config, Fold, Predictive, RaiseTo, Rule, example, parse_board,
};
use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};
use wsolver::table::{
    external::board::{Board, Line, train, train_at},
    streets::Level,
};

const HALF: Algorithm = Algorithm::Predictive(Predictive::Half);
const PD: Algorithm = Algorithm::Predictive(Predictive::PdcfrPlus);
const PC: Algorithm = Algorithm::Predictive(Predictive::PcfrPlus);
const LINEAR: Algorithm = Base(Rule::Linear);
const ALL: &[Algorithm] = &[
    Base(Rule::Classic),
    Base(Rule::Plus),
    LINEAR,
    Base(Rule::LinearPlus),
    Base(Rule::Discount),
    Base(Rule::DiscountPlus),
    Stock,
    Hs15,
    Hs30,
    PC,
    PD,
    HALF,
];
const INITIAL: &[&str] = &[
    "Qs8h3c", "Kc7c2c", "AdKdJd", "5c5d5h", "7c8s9s", "AcTh5d", "Jd8s6c", "AsKsQh", "TdTs2s",
];
const FOLLOWING: &[&str] = &[
    "Ah7d4c9s7h",
    "8d8sQc2h3d",
    "AcKcTc8c2c",
    "6h7h5d8s6s",
    "2d2h2cKdAs",
    "QhJh4s4hJd",
    "9cTdJsKcQc",
    "Ad8c8hQsJc",
    "Ks8s3cQs2d",
];
static STOP: AtomicBool = AtomicBool::new(false);

struct Series {
    name: String,
    seats: usize,
    boards: &'static [&'static str],
    repeats: u64,
    budgets: &'static [u32],
    rules: &'static [Algorithm],
    start: u64,
    stride: u64,
    checks: u32,
    first: usize,
    bet: bool,
    turn: Algorithm,
}

impl Series {
    fn new(name: &str, seats: usize) -> Result<Self, String> {
        if matches!(name, "cost-bet" | "cost-check") {
            if !matches!(seats, 4 | 6) {
                return Err("Choose 4 or 6 dealt seats.".into());
            }
        } else if name.starts_with("quick-") || name.starts_with("confirm-") {
            if !matches!(seats, 3 | 4) {
                return Err("Choose 3 or 4 dealt seats.".into());
            }
        } else if !matches!(seats, 2 | 3 | 6) {
            return Err("Choose 2, 3 or 6 dealt seats.".into());
        }
        let mut s = Self {
            name: name.into(),
            seats,
            boards: INITIAL,
            repeats: 1,
            budgets: &[32],
            rules: ALL,
            start: 0,
            stride: 41,
            checks: 1024,
            first: 3,
            bet: false,
            turn: LINEAR,
        };
        match name {
            "sample" => s.boards = &INITIAL[..1],
            "initial" => {
                s.repeats = 3;
                s.budgets = &[32, 128];
            }
            "following" => {
                s.boards = FOLLOWING;
                s.budgets = &[128];
                s.start = 1_700_000_000;
            }
            _ => s.later()?,
        }
        Ok(s)
    }

    fn line(&self) -> Result<(Line, Vec<Level>), String> {
        let mut preset = example()?;
        let s = &mut preset.preflop;
        let n = self.seats;
        if n == 6 && self.cost() {
            s.line = vec![RaiseTo(5), Fold, Fold, Call, Call];
        } else if n != 6 {
            s.game.stacks = vec![200; n];
            s.game.button = n.saturating_sub(3);
            s.line.truncate(1);
            s.line.resize(n - 1, Call);
        }
        let reply = s
            .schedule
            .solve(&s.game, &s.line, &STOP, |_, _| {})?
            .ok_or("Stopped.")?
            .reply;
        Ok((reply.to_flop(&[Call])?, preset.rounds.remove(0).levels))
    }

    fn sample(&self, board: &Arc<Board>, name: &str, i: usize, rep: u64) -> Result<(), String> {
        let pot = board
            .tree()
            .root()
            .committed()
            .iter()
            .map(|&x| f64::from(x))
            .sum::<f64>();
        let offset = self.start + (rep + self.stride * i as u64) * 1_000_000;
        for j in 0..self.rules.len() {
            let k = (j + i + rep as usize) % self.rules.len();
            let rule = self.rules[k];
            for &batches in self.budgets {
                let batches = if self.cost() && k == 2 { 192 } else { batches };
                let config = Config {
                    batches,
                    draws: 16,
                    threads: 8,
                    rule,
                    max_memory_mb: 256,
                };
                let now = Instant::now();
                let fit = train_at(board.clone(), config, offset, &STOP, |_| {})?
                    .ok_or("Training stopped.")?;
                let elapsed = now.elapsed().as_secs_f64();
                let plan = fit.plan();
                let exact = self.seats == 2;
                let (eval, selected, measured, error, checks) = if exact {
                    let h = fit.policy().heads_up(8, 256, &STOP)?.ok_or("Stopped.")?;
                    (0, h.gap(), h.gap(), 0., 0)
                } else {
                    let skip =
                        plan.start() + if self.checks == 4096 { 60000 } else { 25000 } - plan.end();
                    let d = fit.checkup(skip, self.checks, &STOP)?.ok_or("Stopped.")?;
                    let k = d.changes.len() as f64;
                    let chosen = d.changes.iter().map(|x| x.selected).sum::<f64>() / k;
                    let value = d.changes.iter().map(|x| x.measured.ticks).sum::<f64>() / k;
                    let error = d
                        .changes
                        .iter()
                        .filter_map(|x| x.measured.error)
                        .sum::<f64>()
                        / k;
                    if d.changes.iter().any(|x| x.measured.error.is_none()) {
                        return Err("Missing price uncertainty.".into());
                    }
                    (d.start, chosen, value, error, self.checks)
                };
                let label = match rule {
                    Base(r) if self.name == "initial" || self.name == "sample" => format!("{r:?}"),
                    _ => format!("{rule:?}"),
                };
                println!(
                    "{},{},{name},{rep},{label},{batches},16,{elapsed:.7},{},{},{eval},{:.9},{:.9},{:.9},{exact},{checks}",
                    self.name,
                    self.seats,
                    plan.start(),
                    plan.end(),
                    selected * 100. / pot,
                    measured * 100. / pot,
                    error * 100. / pot
                );
            }
        }
        Ok(())
    }

    fn run(&self, only: Option<usize>) -> Result<(), String> {
        if let Some(id) = only
            && !(1..=self.boards.len()).contains(&id)
        {
            return Err(format!("Choose board 1 through {}.", self.boards.len()));
        }
        let (line, levels) = self.line()?;
        println!(
            "series,seats,flop,rep,rule,batches,draws,elapsed,trainstart,trainend,evalstart,selected,measured,error_mean,exact,check_draws"
        );
        for (i, &name) in self.boards.iter().enumerate() {
            if only.is_some_and(|j| j != i + 1) {
                continue;
            }
            let cards = parse_board(name)?;
            let flop = cards[..3].try_into().unwrap();
            let mut board = Arc::new(line.flop(flop, levels.clone(), 1000)?);
            for stage in 3..=cards.len() {
                if stage > 3 {
                    let rule = if stage == 4 { LINEAR } else { self.turn };
                    let cfg = Config {
                        batches: self.budgets[0],
                        draws: 16,
                        threads: 8,
                        max_memory_mb: 512,
                        rule,
                    };
                    let old = train(board.clone(), cfg, &STOP, |_| {})?.ok_or("Stopped.")?;
                    let mut at = board.tree().root();
                    if stage == 4 && self.bet {
                        if !self.cost() && matches!(self.seats, 2 | 6) {
                            at = at.play(at.actor().unwrap(), Check)?;
                        }
                        at = at.choices().nth(1).ok_or("Bet missing.")?.1;
                        while let Some(actor) = at.actor() {
                            at = at.play(actor, Call)?;
                        }
                    } else {
                        while let Some(actor) = at.actor() {
                            at = at.play(actor, Check)?;
                        }
                    }
                    board = Arc::new(old.advance(
                        at.index(),
                        cards[stage - 1],
                        levels.clone(),
                        1000,
                    )?);
                }
                if stage < self.first {
                    continue;
                }
                for rep in 0..self.repeats {
                    self.sample(&board, &name[..stage * 2], i, rep)?;
                }
            }
        }
        Ok(())
    }
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let (series, seats, which) = match args {
        [] => ("sample", 6, None),
        [name, n, more @ ..] if more.len() <= 1 => (
            name.as_str(),
            n.parse::<usize>().map_err(|_| "Check the seat count.")?,
            more.first()
                .map(|s| s.parse::<usize>())
                .transpose()
                .map_err(|_| "Check the board number.")?,
        ),
        _ => return Err("Use compare [series seats [board number]].".into()),
    };
    Series::new(series, seats)?.run(which)
}
