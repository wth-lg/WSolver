use super::{Candidate, Game, Openings, Seat, opening};

impl Openings {
    /// Compare every subset of the current and requested opening prices,
    /// up to four distinct legal prices (16 games). A check is available
    /// in every game. Other decisions retain the original menus.
    ///
    /// Rows are ordered by number of bets, then by ascending chip amounts.
    /// If several percentages give the same price, keep the first input
    /// percentage for that bet, preferring the original menu over requests.
    /// The original game keeps its complete list even when prices coincide.
    pub fn subsets(game: &Game, seat: Seat, requests: &[u8]) -> Result<Self, &'static str> {
        let mut plan = Self::including_menu(game, seat, requests)?;
        let original = plan.candidates[plan.current].amounts.clone();
        let bets = plan
            .candidates
            .iter()
            .filter(|c| c.amounts.len() == 1)
            .map(|c| (c.chips, c.percentages[0]))
            .collect::<Vec<_>>();
        if bets.len() > 4 {
            return Err("choose at most four different chip prices including your current bets");
        }
        plan.candidates
            .reserve((1 << bets.len()) - plan.candidates.len());
        for mask in 1usize..(1 << bets.len()) {
            if mask.count_ones() < 2 {
                continue;
            }
            let (amounts, percentages): (Vec<_>, Vec<_>) = bets
                .iter()
                .copied()
                .enumerate()
                .filter_map(|(i, bet)| (mask & (1 << i) != 0).then_some(bet))
                .unzip();
            if amounts == original {
                continue;
            }
            let mut variant = game.clone();
            opening(&mut variant, seat).percent.clone_from(&percentages);
            plan.candidates.push(Candidate {
                chips: *amounts.last().unwrap(),
                amounts,
                percentages,
                game: variant,
            });
        }
        plan.candidates.sort_unstable_by(|a, b| {
            (a.amounts.len(), &a.amounts).cmp(&(b.amounts.len(), &b.amounts))
        });
        plan.current = plan
            .candidates
            .iter()
            .position(|c| c.amounts == original)
            .unwrap();
        Ok(plan)
    }
}
