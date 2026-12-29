use super::{tournament::Tournament, training::Training};
use chop_solver::cards::{Card, parse_board};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use wsolver::{
    equity::omaha::{
        deals, parse_hand,
        postflop::{
            Betting, Limits, PrizeTrainOptions, TrainOptions,
            navigation::{
                Explorer, Holding, Next, PrizeExplorer, PrizeNext, PrizeOptions, Step, UpdateOrder,
            },
        },
    },
    icm::postflop::{self, Table},
    pot_limit::{Action, Game, Kind, Menu, Round, Street},
};

pub(super) const NODES: usize = 128;
const TARGET: f64 = 0.1;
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
    pub extended: bool,
    pub tournament: Option<Tournament>,
    pub blocked: [Vec<bool>; 2],
}

pub(super) struct Solved {
    flop: [Card; 3],
    pub chips: Arc<Explorer>,
    pub prizes: Option<PrizeExplorer>,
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

pub(super) fn round(oop: u8, ip: u8, raise: u8) -> Round {
    let menu = |pct| Menu {
        percent: if pct == 0 { vec![] } else { vec![pct] },
        all_in: false,
    };
    let mut round = Round {
        open: [menu(oop), menu(ip)],
        ..Default::default()
    };
    if raise != 0 {
        round.max_raises = 1;
        round.raise = [menu(raise), menu(raise)];
    }
    round
}

impl Spot {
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
                extended: false,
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
                extended: false,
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
                extended: false,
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
        Betting::new(&self.game, NODES)
            .map_err(|_| "Over 128 betting nodes. Remove a size or raise.".into())
    }

    fn work_limit(&self) -> u64 {
        if self.extended && self.game.start == Street::Turn {
            TURN_WORK
        } else {
            TRAIN_WORK
        }
    }

    pub fn check_budget(&self, plan: deals::Estimate, worlds: usize) -> Result<usize, String> {
        if plan.build_bytes > DEAL_BYTES || plan.world_bound > deals::MAX_WORLDS {
            return Err(
                "Deals exceed 32 MiB or the runout limit. Use fewer hands or a later street."
                    .into(),
            );
        }
        // Even before indexing hands, a sweep visits each node and world for both seats.
        // The worker checks the full cost including cells, scratch and goal checks.
        let tree = self.betting()?;
        if self.opening.is_some() {
            self.check_sizes(&tree)?;
        }
        let visits = 2 * tree.tree().node_count() as u64 * worlds as u64;
        if visits > PREP_WORK {
            return Err("Too many decisions and deals. Reduce hands or remove a size.".into());
        }
        let limit = self.work_limit();
        if matches!(tree.tree().root().kind(), Kind::Decision(_))
            && visits * u64::from(self.rounds) > limit
        {
            let help = if self.game.start == Street::Turn
                && !self.extended
                && visits * u64::from(self.rounds) <= TURN_WORK
            {
                "Choose 500M or cut rounds."
            } else {
                "Reduce rounds, hands or sizes."
            };
            return Err(format!(
                "{} rounds exceed {}M work units before gap checks. {help}",
                self.rounds,
                limit / 1_000_000
            ));
        }
        Ok(tree.tree().node_count())
    }

    pub fn solve(self, cancel: &AtomicBool, rounds: &AtomicU32) -> Result<Solved, String> {
        if self.tournament.is_none() {
            return self.solve_with(None, cancel, rounds);
        }
        let table = Table::new(&[40, 40, 20], &[10, 10, 0], &[60., 40., 0.])?;
        let mut game = self.solve_with(Some(&table), cancel, rounds)?;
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

    fn check_sizes(&self, tree: &Betting) -> Result<(), String> {
        // An entered size may be legal on just some lines. Reject it only if
        // it never appears anywhere in the bounded native tree.
        let mut offered = [[false; 3]; 3];
        for i in 0..tree.tree().node_count() {
            let node = tree.tree().node(i).unwrap();
            if let Kind::Decision(seat) = node.kind() {
                let row = &mut offered[node.board_len() - 3];
                for (action, _) in node.choices() {
                    match action {
                        Action::Bet(_) => row[seat] = true,
                        Action::RaiseTo(_) => row[2] = true,
                        _ => {}
                    }
                }
            }
        }
        for (i, r) in [&self.game.flop, &self.game.turn, &self.game.river]
            .into_iter()
            .enumerate()
        {
            let street = super::draft::STREETS[i];
            for (seat, menu) in r.open.iter().enumerate() {
                if !menu.percent.is_empty() && !offered[i][seat] {
                    let who = ["OOP", "IP"][seat];
                    if self.opening.is_some() {
                        return Err(format!(
                            "No legal {street:?} {who} bet. Minimum {} chips unless all-in. Increase the size or enter 0.",
                            self.game.min_bet
                        ));
                    }
                    return Err(format!(
                        "{street:?} {who} bets round to zero on every line. Increase the size or enter 0."
                    ));
                }
            }
            if r.max_raises > 0 && !offered[i][2] {
                return Err(format!(
                    "No legal raise on the {street:?}. Check the stacks and minimum raise, or enter 0."
                ));
            }
        }
        Ok(())
    }

    pub fn plan(&self, cancel: &AtomicBool) -> Result<deals::Plan, String> {
        deals::exact(
            &self.board,
            self.hands.each_ref().map(String::as_str),
            deals::Options {
                threads: self.threads,
                max_bytes: DEAL_BYTES,
            },
            cancel,
        )?
        .ok_or_else(|| String::from("Stopped"))
    }

    pub fn limits(&self) -> Limits {
        Limits {
            threads: self.threads,
            max_bytes: BYTES,
            max_work: PREP_WORK,
        }
    }

    pub fn train_options(&self) -> TrainOptions {
        TrainOptions {
            schedule: self.training.schedule,
            max_iterations: self.rounds,
            target_pct: Some(self.target),
            max_work: self.work_limit(),
            max_bytes: BYTES,
            time_limit: self.extended.then(|| std::time::Duration::from_secs(15)),
        }
    }

    pub fn checked_betting(&self) -> Result<Betting, String> {
        let tree = self.betting()?;
        self.check_sizes(&tree)?;
        Ok(tree)
    }

    fn solve_with(
        &self,
        ledger: Option<&Table>,
        cancel: &AtomicBool,
        rounds: &AtomicU32,
    ) -> Result<Solved, String> {
        let tree = self.checked_betting()?;
        let limits = self.limits();
        let chips = Explorer::solve_with_order(
            tree,
            self.plan(cancel)?,
            limits,
            self.train_options(),
            self.training.order,
            cancel,
            |p| rounds.store(p.iterations, Ordering::Relaxed),
        )?
        .ok_or("Stopped")?;
        // Only the small lesson keeps two policies. Each owns its exact deal plan.
        let prizes = if let Some(table) = ledger {
            let options = PrizeOptions {
                order: self.training.order,
                layout: limits,
                cache: postflop::Limits {
                    max_bytes: BYTES,
                    max_work: PREP_WORK,
                },
                training: PrizeTrainOptions {
                    schedule: self.training.schedule,
                    max_iterations: self.rounds,
                    target_gain: Some(PRIZE_TARGET),
                    max_bytes: BYTES,
                    max_work: TRAIN_WORK,
                    ..Default::default()
                },
            };
            Some(
                PrizeExplorer::solve(
                    self.betting()?,
                    self.plan(cancel)?,
                    table,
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
