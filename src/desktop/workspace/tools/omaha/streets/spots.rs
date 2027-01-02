mod wagers;
use super::{tournament::Tournament, training::Training};
use chop_solver::cards::{Card, parse_board};
use std::sync::Arc;
use std::sync::{Mutex, atomic::AtomicBool};
use wsolver::{
    equity::omaha::{
        deals, parse_hand,
        postflop::{
            self as chips, Betting, Limits, Lock, Method, PrizeTrainOptions, TrainOptions,
            navigation::{
                Explorer, Holding, Next, PrizeExplorer, PrizeNext, PrizeOptions, Step, UpdateOrder,
            },
        },
    },
    icm::postflop::{self, Table},
    pot_limit::{Action, Game, Kind, Round, Street},
};

#[derive(Clone, Copy, Default)]
pub(super) struct Progress {
    pub rounds: u32,
    seconds: f64,
    last: Option<(u32, f64)>,
}

impl Progress {
    pub fn summary(self, goal: &str) -> String {
        let mut line = format!("Round {} / {goal}   ·   {:.1} s", self.rounds, self.seconds);
        if let Some((at, gap)) = self.last {
            line += &format!("   ·   Last gap {:.4}% at round {at}", gap);
        }
        line
    }
}

#[derive(Default)]
pub(super) struct Meter(Mutex<Progress>);

impl Meter {
    pub fn snapshot(&self) -> Progress {
        *self.0.lock().unwrap()
    }
    fn update(&self, p: wsolver::equity::omaha::postflop::Progress) {
        let mut v = self.0.lock().unwrap();
        v.rounds = p.iterations;
        v.seconds = p.elapsed.as_secs_f64();
        if let Some(gap) = p.gap_pct {
            v.last = Some((p.iterations, gap));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Work {
    Regular,
    Turn,
    Full,
    Timed,
}

impl Work {
    pub fn expanded(self) -> bool {
        matches!(self, Self::Full | Self::Timed)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Regular => "200M work cap",
            Self::Turn => "500M work cap · 15 s soft training limit",
            Self::Full => "2B work cap · up to 256 nodes",
            Self::Timed => "5 min soft training limit · up to 256 nodes",
        }
    }
    pub(super) fn limit(self) -> u64 {
        match self {
            Self::Regular => TRAIN_WORK,
            Self::Turn => TURN_WORK,
            Self::Full => 2_000_000_000,
            Self::Timed => u64::MAX,
        }
    }
    pub fn nodes(self) -> usize {
        match self {
            Self::Full | Self::Timed => 256,
            _ => 128,
        }
    }
    fn preparation(self) -> u64 {
        if self.expanded() {
            500_000_000
        } else {
            PREP_WORK
        }
    }
}

const TARGET: f64 = 0.1;
const LOCAL_BYTES: usize = wsolver::MAX_SOLVE_MIB << 20;
const BYTES: usize = 48 << 20;
const DEAL_BYTES: usize = 32 << 20;
const PREP_WORK: u64 = 10_000_000;
const TRAIN_WORK: u64 = 200_000_000;
const TURN_WORK: u64 = 500_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Demo,
    Aces,
    Editor,
}

#[derive(Clone)]
pub(super) struct Spot {
    pub opening: Option<super::blinds::Opening>,
    pub game: Game,
    pub board: String,
    pub hands: [String; 2],
    pub title: &'static str,
    pub lesson: String,
    pub sizes: String,
    pub training: Training,
    pub rounds: u32,
    pub target: f64,
    pub threads: usize,
    pub origin: Origin,
    pub work: Work,
    // The large local allowance reserves space for the retained deal plan.
    pub local_training_bytes: Option<usize>,
    pub tournament: Option<Tournament>,
    pub blocked: [Vec<bool>; 2],
}

pub(super) struct Solved {
    flop: [Card; 3],
    pub chips: Arc<Explorer>,
    pub prizes: Option<PrizeExplorer<Method>>,
    pub bluffs: Option<[f64; 2]>,
}

impl Solved {
    // Only the first three cards share a sorted deal key. Reorder the
    // display on the stack, leaving new streets and the lookup key alone.
    pub fn visible<'a>(&self, public: &[Card], buffer: &'a mut [Card; 5]) -> &'a [Card] {
        let visible = &mut buffer[..public.len()];
        visible[..3].copy_from_slice(&self.flop);
        visible[3..].copy_from_slice(&public[3..]);
        visible
    }
}

pub(super) const PRIZE_TARGET: f64 = 0.000001;

// Eights are the only bluff in the lesson. Condition their starting share
// on the bet, independently for each trained strategy.
fn bluff_share<M>(actions: &[(Action, f64)], hands: &[Holding<'_, M>]) -> Option<f64> {
    let bet = actions.iter().position(|(a, _)| *a == Action::Bet(20))?;
    let weak = parse_hand("8h8d6c5c").ok()?;
    let hand = hands.iter().find(|h| h.combo.cards == weak)?;
    let reach = actions[bet].1;
    (reach > 0.).then(|| hand.share * hand.policy[bet] / reach)
}

fn round(oop: u8, ip: u8, raise: u8) -> Round {
    super::menus::round([oop, ip, raise].map(super::menus::Sizes::One))
}

impl Spot {
    pub const LOCAL_LIMIT: &'static str = if usize::BITS >= 64 {
        "8 GiB local"
    } else {
        "2 GiB local"
    };
    pub fn new(start: Street) -> Self {
        let base = Game {
            start,
            pot: 20,
            stacks: [30; 2],
            min_bet: 1,
            flop: Round::default(),
            turn: Round::default(),
            river: Round::default(),
        };
        match start {
            Street::Turn => Self {
                title: "Can queens call?",
                lesson: "Check, bet 100 and call. Compare the 2 of clubs with a queen that gives OOP three of a kind.".into(),
                game: Game {
                    pot: 100,
                    stacks: [150; 2],
                    turn: round(0, 100, 0),
                    river: round(0, 100, 0),
                    ..base
                },
                board: "KcTd7h4s".into(),
                hands: ["QhQdJh3s", "QcJs9s8c,KsKh9h8d"].map(String::from),
                sizes: "Only IP can bet, for the pot or the rest of IP’s stack if shorter. No raises.".into(),
                rounds: 4096,
                training: Training::default(),
                target: TARGET,
                threads: 2,
                opening: None,
                origin: Origin::Demo,
                work: Work::Regular,
                local_training_bytes:None,
                tournament: None,
                blocked: Default::default(),
            },
            Street::Flop => Self {
                title: "Aces or a straight?",
                lesson: "Compare aces with 6–5 on this low flop. Bet 10 and call, then try a turn shove to see how rivers are averaged.".into(),
                game: Game {
                    flop: round(50, 0, 0),
                    turn: round(0, 100, 0),
                    river: round(100, 0, 0),
                    ..base
                },
                board: "2c3d4h".into(),
                hands: ["QsJs6d5d,AsAh8c7c", "QdJd6c5c,KsKh8d7d"].map(String::from),
                sizes: "OOP can bet half pot on the flop. IP can bet pot on the turn, OOP on the river. No raises.".into(),
                rounds: 256,
                training: Training::default(),
                target: TARGET,
                threads: 2,
                opening: None,
                origin: Origin::Demo,
                work: Work::Regular,
                local_training_bytes:None,
                tournament: None,
                blocked: Default::default(),
            },
            Street::River => Self {
                title: "The shorter stack",
                lesson: "Check, bet 10 and raise to 50. IP can call for just 22 more. See who gets the unmatched chips back.".into(),
                game: Game {
                    stacks: [50, 32],
                    river: round(50, 50, 100),
                    ..base
                },
                board: "Ah7h2c3dKs".into(),
                hands: ["KhQhJcTc,AdAc6s5s", "9s8d7d7c,QdJs5c4c"].map(String::from),
                sizes: "Either seat can bet half pot. One pot-sized raise, capped by the raiser’s stack.".into(),
                rounds: 4096,
                training: Training::default(),
                target: TARGET,
                threads: 2,
                opening: None,
                origin: Origin::Demo,
                work: Work::Regular,
                local_training_bytes:None,
                tournament: None,
                blocked: Default::default(),
            },
        }
    }

    pub fn aces() -> Self {
        let mut spot = Self::new(Street::River);
        spot.origin = Origin::Aces;
        spot.title = "Ace blockers";
        spot.lesson = "Check, bet 50, then compare calls.".into();
        spot.game.pot = 100;
        spot.game.stacks = [300; 2];
        spot.game.river = round(0, 50, 0);
        spot.board = "Ks8s4s2d7c".into();
        spot.hands = ["AsQhKd9c,AhQhKd9c", "AsQsQd6d,JsTsJd6c:0.1,QcJh6h3d:0.1"].map(String::from);
        spot.blocked = [vec![false; 2], vec![false; 3]];
        spot.sizes = "Only IP can bet half the pot. No raises.".into();
        spot.rounds = 256;
        spot.threads = 1;
        spot
    }

    pub fn tournament(example: Tournament) -> Self {
        let ip = match example {
            Tournament::Weak40 => "9s8s4c5c:0.6,8h8d6c5c:0.4",
            Tournament::Weak55 => "9s8s4c5c:0.45,8h8d6c5c:0.55",
        };
        let mut spot = Self::new(Street::River);
        spot.tournament = Some(example);
        spot.game.stacks = [30; 2];
        spot.game.river = round(0, 100, 0);
        spot.board = "AsKsQs7s2d".into();
        spot.hands = ["JsAhAc3d", ip].map(String::from);
        spot.title = "Call or fold?";
        spot.lesson =
            "Choose Check, then Bet 20. Switch between two solves on the same line.".into();
        spot.sizes = "IP can bet the pot. No raises.".into();
        spot.rounds = 8192;
        spot.target = 0.0001;
        spot.training.order = UpdateOrder::Alternating;
        spot
    }

    pub fn counts(&self) -> String {
        let [a, b] = self.blocked.each_ref().map(|v| v.len());
        let blocked = self.blocked.iter().flatten().filter(|&&x| x).count();
        format!("{a} OOP / {b} IP   ·   {blocked} fully blocked")
    }

    fn betting(&self) -> Result<Betting, String> {
        Betting::new(&self.game, self.work.nodes()).map_err(|_| {
            if self.work.expanded() {
                "Over 256 betting nodes. Remove a size or raise."
            } else {
                "Over 128 betting nodes. Choose 2B for 256 nodes or remove a size."
            }
            .into()
        })
    }

    pub fn deal_bytes(&self) -> usize {
        if self.local_training_bytes.is_some() {
            LOCAL_BYTES
        } else {
            DEAL_BYTES
        }
    }

    fn training_bytes(&self) -> usize {
        self.local_training_bytes.unwrap_or(BYTES)
    }

    pub fn local_allowance(plan: deals::Estimate) -> Result<usize, String> {
        LOCAL_BYTES
            .checked_sub(plan.retained_bytes)
            .ok_or_else(|| "The private deals exceed the local memory allowance.".into())
    }

    fn local_deals(&self) -> bool {
        self.local_training_bytes.is_some() && self.work == Work::Timed
    }

    fn preparation_work(&self) -> u64 {
        if self.local_deals() {
            u64::MAX
        } else {
            self.work.preparation()
        }
    }

    pub fn check_budget(&self, plan: deals::Estimate, worlds: usize) -> Result<usize, String> {
        if !self.local_deals() && plan.world_bound > deals::MAX_WORLDS {
            let per_pair = plan.runouts_per_pair;
            let limit = deals::MAX_WORLDS / per_pair;
            let pairs = worlds / per_pair;
            return Err(format!(
                "{pairs} legal pairs × {per_pair} runouts. Keep up to {limit} pairs or choose 5 min and the local limit."
            ));
        }
        if plan.build_bytes > self.deal_bytes() {
            return Err(if self.local_training_bytes.is_none() {
                "Deals exceed 32 MiB. Choose the local memory limit or reduce the ranges."
            } else {
                "Deals exceed the local memory allowance. Use fewer hands."
            }
            .into());
        }
        // Even before indexing hands, a sweep visits each node and world for both seats.
        // The worker checks the full cost including cells, scratch and goal checks.
        let tree = self.betting()?;
        // Old custom single-size setups were validated at solve time. Keep
        // them editable, but reject unusable lists before save or training.
        if self.opening.is_some() || super::menus::several(&self.game) {
            wagers::check(&self.game, tree.tree(), self.opening.is_some())?;
        }
        let visits = 2 * tree.tree().node_count() as u64 * worlds as u64;
        if visits > self.preparation_work() {
            if !self.work.expanded() && visits <= Work::Full.preparation() {
                return Err(
                    "Setup exceeds the current work limit. Choose 2B or reduce hands or sizes."
                        .into(),
                );
            }
            return Err("Choose 5 min and the local limit or reduce hands or sizes.".into());
        }
        let limit = self.work.limit();
        if matches!(tree.tree().root().kind(), Kind::Decision(_))
            && visits * u64::from(self.rounds) > limit
        {
            let help = if self.game.start == Street::Turn
                && self.work == Work::Regular
                && visits * u64::from(self.rounds) <= TURN_WORK
            {
                "Choose 500M or cut rounds."
            } else if !self.work.expanded() && visits * u64::from(self.rounds) <= Work::Full.limit()
            {
                "Choose 2B or cut rounds."
            } else {
                "Choose 5 min or reduce rounds."
            };
            return Err(format!(
                "{} rounds exceed {}M work units before gap checks. {help}",
                self.rounds,
                limit / 1_000_000
            ));
        }
        Ok(tree.tree().node_count())
    }

    pub fn ledger() -> Result<Table, String> {
        Table::new(&[40, 40, 20], &[10, 10, 0], &[60., 40., 0.])
    }

    pub fn prize_options(&self) -> PrizeOptions<Method> {
        PrizeOptions {
            order: self.training.order,
            layout: self.limits(),
            cache: postflop::Limits {
                max_bytes: self.training_bytes(),
                max_work: PREP_WORK,
            },
            training: PrizeTrainOptions {
                schedule: self.training.method.schedule(),
                max_iterations: self.rounds,
                target_gain: Some(PRIZE_TARGET),
                max_bytes: self.training_bytes(),
                max_work: TRAIN_WORK,
                time_limit: None,
            },
        }
    }

    pub fn solve(self, cancel: &AtomicBool, progress: &Meter) -> Result<Solved, String> {
        let mut game = self.solve_locked(&[], cancel, progress)?;
        if self.tournament.is_none() {
            return Ok(game);
        }
        let check = [Step::Play(0, Action::Check)];
        if let Some(prizes) = &game.prizes
            && let PrizeNext::Act { actions, hands, .. } = prizes.replay(&check)?.next
            && let Next::Act {
                actions: chip_actions,
                hands: chip_hands,
                ..
            } = game.chips.replay(&check)?.next
            && let Some(prize_share) = bluff_share(&actions, &hands)
            && let Some(chip_share) = bluff_share(&chip_actions, &chip_hands)
        {
            game.bluffs = Some([prize_share, chip_share]);
        }
        Ok(game)
    }

    pub fn plan(&self, cancel: &AtomicBool) -> Result<deals::Plan, String> {
        let scope = if self.local_deals() {
            // Library, locks and comparisons can reach the worker directly.
            let quote = self.price(cancel)?;
            if quote.total_bytes > LOCAL_BYTES {
                return Err(format!(
                    "{} MiB total exceeds the local limit. Use fewer hands or sizes.",
                    quote.total_bytes.div_ceil(1 << 20)
                ));
            }
            deals::Scope::Local
        } else {
            deals::Scope::Standard
        };
        scope
            .exact(
                &self.board,
                self.hands.each_ref().map(String::as_str),
                deals::Options {
                    threads: self.threads,
                    max_bytes: self.deal_bytes(),
                },
                cancel,
            )?
            .ok_or_else(|| String::from("Stopped"))
    }

    pub fn limits(&self) -> Limits {
        Limits {
            threads: self.threads,
            max_bytes: self.training_bytes(),
            max_work: self.preparation_work(),
        }
    }

    pub fn train_options(&self) -> TrainOptions<Method> {
        TrainOptions {
            schedule: self.training.method.schedule(),
            max_iterations: self.rounds,
            target_pct: Some(self.target),
            max_work: self.work.limit(),
            max_bytes: self.training_bytes(),
            time_limit: match self.work {
                Work::Turn => Some(std::time::Duration::from_secs(15)),
                Work::Timed => Some(std::time::Duration::from_secs(300)),
                _ => None,
            },
        }
    }

    fn price(&self, cancel: &AtomicBool) -> Result<chips::SolveEstimate, String> {
        let estimate = if self.local_deals() {
            chips::estimate_local_solve
        } else {
            chips::estimate_solve
        };
        estimate(
            &self.betting()?,
            &self.board,
            self.hands.each_ref().map(String::as_str),
            self.threads,
            self.train_options(),
            self.training.order,
            cancel,
        )?
        .ok_or_else(|| "Stopped".to_owned())
    }

    pub fn quote(&mut self) -> Result<chips::SolveEstimate, String> {
        let q = self.price(&AtomicBool::new(false))?;
        if self.local_training_bytes.is_some() {
            self.local_training_bytes = Some(
                LOCAL_BYTES
                    .checked_sub(q.deals.retained_bytes)
                    .ok_or("The retained deals exceed the local memory limit.")?,
            );
        }
        Ok(q)
    }

    pub fn checked_betting(&self) -> Result<Betting, String> {
        let tree = self.betting()?;
        wagers::check(&self.game, tree.tree(), self.opening.is_some())?;
        Ok(tree)
    }

    pub fn solve_locked(
        &self,
        locks: &[Lock],
        cancel: &AtomicBool,
        progress: &Meter,
    ) -> Result<Solved, String> {
        let tree = self.checked_betting()?.with_locks(locks.iter().cloned())?;
        let limits = self.limits();
        let chips = Explorer::solve_with_order(
            tree,
            self.plan(cancel)?,
            limits,
            self.train_options(),
            self.training.order,
            cancel,
            |p| progress.update(p),
        )?
        .ok_or("Stopped")?;
        // Only the small lesson keeps two policies. Each owns its exact deal plan.
        let prizes = if self.tournament.is_some() {
            let options = self.prize_options();
            Some(
                PrizeExplorer::solve(
                    self.betting()?.with_locks(locks.iter().cloned())?,
                    self.plan(cancel)?,
                    &Self::ledger()?,
                    options,
                    cancel,
                    |_| {},
                )?
                .ok_or("Stopped")?,
            )
        } else {
            None
        };
        let order = parse_board(&self.board)?;
        Ok(Solved {
            flop: [order[0], order[1], order[2]],
            chips: chips.into(),
            prizes,
            bluffs: None,
        })
    }
}
