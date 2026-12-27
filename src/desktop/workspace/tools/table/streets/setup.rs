use super::*;
use chop_solver::cards::{parse_board, parse_card};
use wsolver::table::deals::streets::{estimate, exact};

#[derive(Clone, PartialEq)]
pub(super) struct Draft {
    stacks: [String; 3],
    ranges: [String; 3],
    flop: String,
    turn: String,
    rivers: String,
    pub(super) sizes: [String; 4],
    rounds: String,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            stacks: ["10", "16", "22"].map(String::from),
            ranges: ["AcAh", "KcKs,QdQs:0.5", "9s9c"].map(String::from),
            flop: "2c 3d 4h".into(),
            turn: "7s".into(),
            rivers: "8s, Kd:2, Kc, 9d:2, Qh".into(),
            sizes: ["4", "2", "2", "2"].map(String::from),
            rounds: "256".into(),
        }
    }
}

fn number(value: &str, label: &str, min: u32, max: u32) -> Result<u32, String> {
    if value.len() > 3 {
        return Err(format!("{label} needs a whole number from {min} to {max}."));
    }
    value
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|v| (min..=max).contains(v))
        .ok_or_else(|| format!("{label} needs a whole number from {min} to {max}."))
}

impl Draft {
    pub(super) fn solve(self, cancel: &AtomicBool) -> Result<Explorer, String> {
        let [btn, sb, bb] = &self.stacks;
        let stacks = [
            number(btn, "Button stack", 1, 100)?,
            number(sb, "Small blind stack", 1, 100)?,
            number(bb, "Big blind stack", 2, 100)?,
        ];
        let [raise, flop, turn, river] = &self.sizes;
        let menu = |n| {
            vec![Menu {
                to: vec![n],
                all_in: false,
            }]
        };
        let game = Game {
            stacks: stacks.to_vec(),
            button: 0,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: menu(number(raise, "Raise to", 4, 100)?),
            allow_limps: true,
        };
        let post = Postflop {
            flop: menu(number(flop, "Flop bet", 2, 100)?),
            turn: menu(number(turn, "Turn bet", 2, 100)?),
            river: menu(number(river, "River bet", 2, 100)?),
        };
        let options = Options {
            threads: 3,
            max_iterations: number(&self.rounds, "Round limit", 1, 512)?,
            target_ticks: Some(0.001),
            max_memory_mb: 32,
        };
        if self.ranges.iter().any(|r| r.len() > 256 || !r.is_ascii()) {
            return Err("Use up to 256 plain characters per range. Try AcAh, AdAs:0.5.".into());
        }
        if self.flop.len() > 32 || !matches!(parse_board(&self.flop),Ok(cards) if cards.len()==3) {
            return Err("Use three different flop cards, like 2c 3d 4h.".into());
        }
        let turn = parse_card(self.turn.trim()).map_err(|_| "Use one turn card, like 7s.")?;
        if self.rivers.len() > 64 || self.rivers.split(',').count() > 5 {
            return Err("Use 1–5 rivers in up to 64 characters, like 8s, Kd:2.".into());
        }
        let mut rivers = Vec::new();
        let mut boards = Vec::new();
        for item in self.rivers.split(',') {
            let (rank, weight) = item.split_once(':').unwrap_or((item, "1"));
            let card = parse_card(rank.trim())
                .map_err(|_| "Separate river cards with commas, like 8s, Kd:2.")?;
            if rivers.iter().any(|&(c, _)| c == card) {
                return Err("List each river only once.".into());
            }
            let weight = weight
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|w| (0.01..=99.).contains(w) && (*w * 100.).round() / 100. == *w)
                .ok_or("Use river weights from 0.01 to 99 with up to two decimal places.")?;
            rivers.push((card, weight));
            boards.push((
                format!("{}{}{}", self.flop, card_name(turn), card_name(card)),
                weight,
            ));
        }
        let boards = boards
            .iter()
            .map(|(b, w)| (b.as_str(), *w))
            .collect::<Vec<_>>();
        let ranges = self.ranges.each_ref().map(String::as_str);
        let count = estimate(&ranges, &boards)?.candidates;
        if count > 64 {
            return Err(format!(
                "{count} hand and river combinations exceed 64. Try fewer rivers or specific hands like AcAh instead of AA."
            ));
        }
        let deals = exact(&ranges, &boards, options.threads, cancel)?.ok_or("Stopped")?;
        rivers.retain(|&(card, _)| deals.iter().any(|s| s.board(Street::River)[4] == card));
        let tree = Tree::new(&game, &post, 5000)?;
        Explorer::train(self, stacks, tree, deals, rivers, options, cancel)
    }
}
