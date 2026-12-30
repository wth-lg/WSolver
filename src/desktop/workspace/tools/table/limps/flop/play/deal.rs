use super::{Arc, Practice, Screen, Study};
use chop_solver::equity::combo_index;
use wsolver::table::sampled::six::flop::Prices;

pub(in super::super) struct Next {
    pub round: u32,
    pub hand: Practice,
    pub prices: [Prices; 2],
}

pub(super) fn launch(
    study: Arc<Study>,
    last: u32,
    keep: Option<[u8; 2]>,
    through: bool,
) -> Screen<Next> {
    Screen::launch(move |stop| {
        let round = last.checked_add(1).ok_or("Start a new session.")?;
        let known = keep.map(|[a, b]| combo_index(a, b) as u16);
        let mut hand = study.practice(round, known, stop)?.ok_or("Deal stopped.")?;
        hand.play_to_river(through)?;
        let [a, b] = hand.cards(hand.hero()).unwrap();
        let prices = study
            .price_twice(0, combo_index(a, b) as u16, stop)?
            .ok_or("Pricing stopped.")?;
        Ok(Next {
            round,
            hand,
            prices,
        })
    })
}
