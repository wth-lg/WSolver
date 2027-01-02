use super::{
    blinds::Opening,
    menus::{self, Sizes},
    spots::{Origin, Spot, Work},
    training::Training,
};
use chop_solver::cards::{Card, parse_board};
use wsolver::{
    equity::omaha::{deals, parse_range},
    pot_limit::{Game, Round, Street},
};

pub(super) const STREETS: [Street; 3] = [Street::Flop, Street::Turn, Street::River];

#[derive(Clone)]
pub(super) struct Draft {
    pub opening: Option<Opening>,
    pub board: String,
    pub pot: String,
    pub stacks: [String; 2],
    pub hands: [String; 2],
    pub sizes: [[String; 3]; 3],
    pub training: Training,
    pub picker: Option<Training>,
    pub rounds: String,
    pub target: String,
    pub threads: String,
    pub work: Work,
    pub local: bool,
}

impl From<&Spot> for Draft {
    fn from(spot: &Spot) -> Self {
        let g = &spot.game;
        Self {
            opening: spot.opening,
            board: spot.board.clone(),
            pot: g.pot.to_string(),
            stacks: g.stacks.map(|x| x.to_string()),
            hands: spot.hands.clone(),
            sizes: [&g.flop, &g.turn, &g.river].map(|r| {
                [&r.open[0], &r.open[1], &r.raise[0]].map(|m| menus::percentages(&m.percent))
            }),
            training: spot.training,
            picker: None,
            rounds: spot.rounds.to_string(),
            target: spot.target.to_string(),
            threads: spot.threads.to_string(),
            work: spot.work,
            local: spot.local_training_bytes.is_some(),
        }
    }
}

pub(super) const MAX_HANDS: usize = deals::MAX_HANDS;
pub(super) const TEXT_LIMIT: usize = crate::desktop::fields::INLINE_BYTES;

pub(super) fn large_ranges(ranges: &[String; 2]) -> bool {
    ranges
        .iter()
        .any(|s| s.len() > 4096 || s.split(',').count() > 64)
}

fn mask(cards: &[Card]) -> u64 {
    cards.iter().fold(0, |bits, card| bits | (1 << card))
}

fn range(text: &str, seat: &str) -> Result<Vec<u64>, String> {
    if text.len() > TEXT_LIMIT
        || !text.is_ascii()
        || text.trim().is_empty()
        || text.split(',').count() > MAX_HANDS
    {
        return Err(format!(
            "{seat} needs 1–{MAX_HANDS} comma-separated hands, up to {TEXT_LIMIT} ASCII characters."
        ));
    }
    let mut hands = Vec::new();
    let mut seen = std::collections::HashMap::new();
    for (i, entry) in text.split(',').enumerate() {
        let n = i + 1;
        if entry
            .split_once(':')
            .is_some_and(|(_, w)| w.trim().len() > 8)
        {
            return Err(format!(
                "{seat} hand {n} needs a weight up to 8 characters, like 0.25."
            ));
        }
        let combo = parse_range(entry).map_err(|_| {
            format!("{seat} hand {n} needs four distinct cards and an optional weight above 0 through 1.")
        })?;
        let cards = mask(&combo[0].cards);
        if let Some(first) = seen.insert(cards, i) {
            return Err(format!(
                "{seat} hand {n} repeats hand {}. Enter it once with its weight.",
                first + 1
            ));
        }
        hands.push(cards);
    }
    Ok(hands)
}

fn chips(value: &str) -> Result<u32, String> {
    value
        .trim()
        .parse()
        .ok()
        .filter(|n| (1..=9999).contains(n))
        .ok_or_else(|| "Use 1 to 9999 whole chips for the pot and each stack.".into())
}

impl Draft {
    const BET_BOARD: &'static str = "KcTd7h4s2c";
    const BET_HANDS: [&'static str; 2] = ["KhKs9h8d,QcJs9s8c", "QhQdJh3s"];

    pub fn is_sizing_example(spot: &Spot) -> bool {
        spot.board == Self::BET_BOARD && spot.hands == Self::BET_HANDS
    }

    pub fn sizing() -> Self {
        let mut draft = Self::from(&Spot::new(Street::River));
        draft.board = Self::BET_BOARD.into();
        draft.hands = Self::BET_HANDS.map(String::from);
        draft.pot = "100".into();
        draft.stacks = ["150".into(), "150".into()];
        draft.sizes[2] = ["50", "0", "0"].map(String::from);
        draft.training.order =
            wsolver::equity::omaha::postflop::navigation::UpdateOrder::Alternating;
        draft.target = "0.01".into();
        draft
    }

    const MENU_HANDS: [&'static str; 2] = [
        "KhKs9h8d,AdAc9d8s,JhJc9s8c,6d5dQh3s",
        "QdQcAs6c,TcTh2h9c,AhKd3cJd,7c8h5s3d",
    ];

    pub fn bet_menu() -> Self {
        let mut draft = Self::sizing();
        draft.hands = Self::MENU_HANDS.map(String::from);
        draft.stacks = ["500", "500"].map(String::from);
        draft.sizes[2][0] = "50,100".into();
        draft.rounds = "8192".into();
        draft.target = "0.001".into();
        draft
    }

    pub fn is_bet_menu(&self) -> bool {
        self.opening.is_none()
            && self.board == Self::BET_BOARD
            && self.hands == Self::MENU_HANDS
            && self.stacks == ["500", "500"]
            && self.pot == "100"
            && self.sizes[2] == ["50,100", "0", "0"]
    }

    pub fn wider_turn() -> Self {
        let mut draft = Self::from(&Spot::new(Street::Turn));
        draft.board = "Ah7h2c3d".into();
        draft.hands = super::wide::HANDS.map(String::from);
        draft.stacks = ["100".into(), "100".into()];
        draft.rounds = "64".into();
        draft
    }

    pub fn turn_river() -> Self {
        let mut draft = Self::wider_turn();
        for hands in &mut draft.hands {
            *hands = hands.split(',').take(24).collect::<Vec<_>>().join(",");
        }
        draft.stacks = ["450".into(), "450".into()];
        draft.rounds = "160".into();
        for street in &mut draft.sizes[1..] {
            *street = ["100".into(), "100".into(), "0".into()];
        }
        draft
    }

    pub fn wide_river() -> Self {
        let mut draft = Self::from(&Spot::new(Street::River));
        draft.board = "Ah7h2c3dKc".into();
        draft.hands = [
            "KhQhJcTc:0.6, AdAc6s5s, QcJs9s8c:0.25, 7s7dJhTh:0.8, AsKsKd6h, 5d4h3c2h:0.4, 9d9h8d8s:0.7, QsTs6c4s:0.35",
            "9s8d7d7c, QdJs5c4c:0.4, AsAcJdJc:0.2, 5h4hTh9h, 7s6s5s3h:0.75, KdKh8s6d:0.5",
        ].map(String::from);
        draft.pot = "30".into();
        draft.stacks = ["70".into(), "46".into()];
        draft.sizes[2] = ["50".into(), "40".into(), "75".into()];
        draft.rounds = "1024".into();
        draft
    }

    pub fn board(&self) -> Result<Vec<Card>, String> {
        if self.board.len() <= 64
            && self.board.is_ascii()
            && let Ok(cards) = parse_board(&self.board)
            && (3..=5).contains(&cards.len())
            && (self.opening.is_none() || cards.len() == 3)
        {
            return Ok(cards);
        }
        if self.opening.is_some() {
            return Err("Use exactly three distinct flop cards, like Kc Td 7h.".into());
        }
        Err("Use 3, 4 or 5 distinct board cards, like KcTd7h4s.".into())
    }

    pub fn spot(&self) -> Result<(Spot, usize), String> {
        let board = self.board()?;
        let start = board.len() - 3;
        let oop = range(&self.hands[0], "OOP")?;
        let ip = range(&self.hands[1], "IP")?;
        // Track support by input position, even if the same cards appear in both seats.
        let dead = mask(&board);
        let mut blocked = [vec![true; oop.len()], vec![true; ip.len()]];
        let mut pairs = 0;
        for (i, a) in oop.iter().enumerate() {
            for (j, b) in ip.iter().enumerate() {
                if (a | b) & dead == 0 && a & b == 0 {
                    pairs += 1;
                    blocked[0][i] = false;
                    blocked[1][j] = false;
                }
            }
        }
        if pairs == 0 {
            return Err(
                "No legal pair. Check for cards shared with the board or the other seat.".into(),
            );
        }
        let mut sizes = Vec::new();
        let mut streets = [Round::default(), Round::default(), Round::default()];
        for i in start..3 {
            let street = STREETS[i];
            let mut values = [Sizes::One(0); 3];
            for (j, text) in self.sizes[i].iter().enumerate() {
                let label = ["OOP bet", "IP bet", "raise"][j];
                values[j] = Sizes::parse(text, j == 2)
                    .map_err(|why| format!("{street:?} {label}. {why}"))?;
            }
            let [a, b, r] = values;
            if a.values().is_empty() && b.values().is_empty() && !r.values().is_empty() {
                return Err(format!(
                    "Add an opening bet on the {street:?} or set its raise to 0."
                ));
            }
            streets[i] = menus::round(values);
            let [a, b, r] = values.map(|v| v.text());
            sizes.push(format!("{street:?}   {a}% / {b}%   ·   raise {r}%"));
        }
        let game = if let Some(opening) = self.opening {
            opening.line()[2].flop(streets)?.game
        } else {
            let [flop, turn, river] = streets;
            Game {
                start: STREETS[start],
                pot: chips(&self.pot)?,
                stacks: [chips(&self.stacks[0])?, chips(&self.stacks[1])?],
                min_bet: 1,
                flop,
                turn,
                river,
            }
        };
        let Game { pot, stacks, .. } = game;
        let rounds = self
            .rounds
            .trim()
            .parse()
            .ok()
            .filter(|r| (1..=100_000).contains(r))
            .ok_or("Use 1 to 100,000 whole rounds.")?;
        let threads = self
            .threads
            .trim()
            .parse()
            .ok()
            .filter(|r| (1..=2).contains(r))
            .ok_or("Choose 1 or 2 workers.")?;
        let target = self
            .target
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| (0.0001..=100.).contains(v) && v.to_string().len() <= 8)
            .ok_or("Use a gap goal from 0.0001 to 100 percent of the pot, up to 8 characters.")?;
        let total = oop.len() * ip.len();
        let projection = deals::estimate(
            &self.board,
            self.hands.each_ref().map(String::as_str),
            threads,
        )?;
        let worlds = pairs * projection.runouts_per_pair;
        let wide = start == 1 && self.hands == super::wide::HANDS;
        let both = start == 1
            && self.sizes[1..].iter().all(|s| s[..2] == ["100", "100"])
            && self.sizes[2][2] == "0"
            && matches!(self.sizes[1][2].as_str(), "0" | "100");
        let spot = Spot {
            game,
            opening: self.opening,
            board: self.board.clone(),
            hands: self.hands.clone(),
            training: self.training,
            rounds,
            target,
            threads,
            origin: Origin::Editor,
            tournament: None,
            blocked,
            work: match self.work {
                Work::Turn if start != 1 => Work::Regular,
                w => w,
            },
            local_training_bytes: self
                .local
                .then(|| Spot::local_allowance(projection))
                .transpose()?,
            title: if let Some(opening) = self.opening {
                opening.title()
            } else if self.is_bet_menu() {
                "Two river bets"
            } else if both {
                "Turn & river"
            } else if wide {
                "Wider turn"
            } else {
                "Custom game"
            },
            lesson: if self.opening.is_some() {
                format!("{pairs} of {total} pairs · {worlds} deals")
            } else if both {
                let unit = if pairs == 1 { "pair" } else { "pairs" };
                format!(
                    "{pairs} {unit} × {} rivers = {worlds} deals",
                    projection.runouts_per_pair
                )
            } else if start == 1 {
                format!(
                    "{pairs} of {total} pairs · {} rivers each",
                    projection.runouts_per_pair
                )
            } else {
                format!("{pairs} of {total} pairs fit after card removal.")
            },
            sizes: if both {
                let raises = if self.sizes[1][2] == "100" {
                    "One pot raise on turn only."
                } else {
                    "No raises."
                };
                format!(
                    "Either seat can bet pot, capped at all-in. {raises} All legal rivers included."
                )
            } else if wide
                && stacks == [pot; 2]
                && self.sizes[1..].iter().all(|row| *row == ["0", "100", "0"])
            {
                format!(
                    "OOP checks. IP can check or bet all {pot} chips. No raises on either street."
                )
            } else {
                sizes.join("\n")
            },
        };
        let nodes = spot.check_budget(projection, worlds)?;
        Ok((spot, nodes))
    }
}
