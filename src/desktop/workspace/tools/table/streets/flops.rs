use super::{Card, Mode, Scenario, Street, Tree, card_name, chance};
use chop_solver::cards::parse_board;
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Game,
    deals::streets::{estimate, exact},
    streets::Postflop,
};

// One entry per distinct public prefix, in input order. Only the flop
// is sorted for matching. Keep its first spelling on the felt.
pub(super) struct Prefix {
    pub cards: Vec<Card>,
    pub key: Vec<Card>,
    pub name: String,
}

impl Prefix {
    pub fn street(&self) -> &'static str {
        match self.key.len() {
            3 => "Flop",
            4 => "Turn",
            _ => "River",
        }
    }

    pub fn dealt(&self) -> &[Card] {
        if self.cards.len() == 3 {
            &self.cards
        } else {
            &self.cards[self.cards.len() - 1..]
        }
    }
}

fn add_prefixes(prefixes: &mut Vec<Prefix>, mut cards: Vec<Card>) -> Result<(), String> {
    let mut key = cards.clone();
    key[..3].sort_unstable();
    for len in 3..=key.len() {
        if let Some(old) = prefixes.iter().find(|p| p.key == key[..len]) {
            cards[..len].copy_from_slice(&old.cards);
            continue;
        }
        let first = if len == 3 { 0 } else { len - 1 };
        let parent = &key[..first];
        if prefixes
            .iter()
            .filter(|p| p.key.len() == len && p.key.starts_with(parent))
            .count()
            == 3
        {
            return Err("Each draw supports up to three choices.".into());
        }
        prefixes.push(Prefix {
            cards: cards[..len].to_vec(),
            key: key[..len].to_vec(),
            name: cards[first..len].iter().map(|&c| card_name(c)).collect(),
        });
    }
    Ok(())
}

pub(super) struct Chance {
    pub index: usize,
    pub before: String,
    pub now: String,
    pub available: bool,
}

pub(super) fn build(
    game: &Game,
    post: &Postflop,
    ranges: &[String],
    text: &str,
    mode: Mode,
    threads: usize,
    cancel: &AtomicBool,
) -> Result<(Tree, Vec<Scenario>, Vec<Prefix>), String> {
    // The fixed cash lesson has five paths, but at most three choices at
    // any draw. Editable setups keep their original three-board limit.
    let paths = mode != Mode::Flops;
    let limit = if mode == Mode::Cash { 5 } else { 3 };
    if text.len() > 128 || text.split(',').count() > limit {
        return Err("Use 1–3 boards in up to 128 bytes. Separate them with commas.".into());
    }
    let mut prefixes = Vec::new();
    let mut boards = Vec::new();
    let (width, help) = if paths {
        (
            5,
            "Each path needs five different cards in order, like 2c6d8h7sJd:2. Use commas between paths.",
        )
    } else {
        (
            3,
            "Give each flop three different cards, like 7c6d2h. For five cards, choose Selected paths.",
        )
    };
    for item in text.split(',') {
        let (board, weight) = item.split_once(':').unwrap_or((item, "1"));
        let cards = parse_board(board.trim())
            .ok()
            .filter(|c| c.len() == width)
            .ok_or(help)?;
        let weight = weight
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.)
            .ok_or("Use a positive weight after the colon or omit it for weight 1.")?;
        add_prefixes(&mut prefixes, cards)?;
        boards.push((board.trim(), weight));
    }
    let ranges = ranges.iter().map(String::as_str).collect::<Vec<_>>();
    let count = estimate(&ranges, &boards)?.candidates;
    // Include even blocked tuples before enumeration. Each displayed step
    // retains one f64 per deal for Back, at most 256 KiB at this limit.
    if paths && count > 4096 {
        return Err(format!(
            "{count} possible deals exceed 4,096 before blockers. Use fewer paths or exact hands like AsAd."
        ));
    }
    if count > 32768 {
        return Err(format!(
            "{count} possible deals exceed 32,768 before blockers. Use fewer flops or exact hands like AsAd instead of AA."
        ));
    }
    let tree = Tree::new(game, post, 5000)?;
    let deals = exact(&ranges, &boards, threads, cancel)
        .map_err(|e| format!("{e} Check for cards shared between hands or the board."))?
        .ok_or("Stopped")?;
    Ok((tree, deals, prefixes))
}

// Compare the same siblings twice. The prior conditions only on the
// visible board, while mass also includes every action, including folds.
pub(super) fn chances(
    prefixes: &[Prefix],
    parent: Option<usize>,
    deals: &[Scenario],
    mass: &[f64],
) -> Vec<Chance> {
    let visible = parent.map_or(&[][..], |i| prefixes[i].key.as_slice());
    let len = (visible.len() + 1).max(3);
    let mut prior = [0.; 3];
    let mut line = [0.; 3];
    let siblings: Vec<_> = prefixes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.key.len() == len && p.key.starts_with(visible))
        .collect();
    for (i, (_, prefix)) in siblings.iter().enumerate() {
        for (s, &p) in deals.iter().zip(mass) {
            if s.board(Street::River).starts_with(&prefix.key) {
                prior[i] += s.probability;
                line[i] += p;
            }
        }
    }
    let display = |weights: &[f64; 3], i: usize| {
        let multiple = weights.iter().filter(|&&v| v > 0.).nth(1).is_some();
        chance(weights[i], weights.iter().sum(), multiple)
    };
    siblings
        .into_iter()
        .enumerate()
        .map(|(i, (index, _))| Chance {
            index,
            before: display(&prior, i),
            now: display(&line, i),
            available: line[i] > 0.,
        })
        .collect()
}
