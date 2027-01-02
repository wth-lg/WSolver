//! Values consumed by the board grid, ordered by combination then action.
use super::*;

pub(in super::super) struct Range {
    pub cards: Vec<Card>,
    pub who: &'static str,
    pub actions: Vec<Move>,
    pub names: Vec<String>,
    probability: Vec<f64>,
    values: Vec<[f64; 2]>,
}

impl Range {
    pub fn new(
        cards: Vec<Card>,
        who: &'static str,
        actions: Vec<Move>,
        names: Vec<String>,
    ) -> Self {
        Self {
            cards,
            who,
            names,
            values: vec![[0.; 2]; 1326 * actions.len()],
            actions,
            probability: vec![0.; 1326],
        }
    }
    pub fn from_board(p: &Analysis, policy: &Policy) -> Self {
        let b = policy.board();
        let node = b.tree().node(p.index).unwrap();
        let who = seat(b.line().game().stacks.len(), p.seat);
        let names = p.actions.iter().map(|&a| prices::name(node, a)).collect();
        let mut out = Self::new(b.cards().to_vec(), who, p.actions.clone(), names);
        for (h, v) in p.hands() {
            out.set(
                h,
                v.probability,
                v.strategy()
                    .iter()
                    .enumerate()
                    .map(|(i, &w)| [w, v.price(i).unwrap().ticks / 2.]),
            );
        }
        out
    }
    pub fn set(&mut self, id: usize, weight: f64, moves: impl ExactSizeIterator<Item = [f64; 2]>) {
        let k = self.actions.len();
        assert_eq!(moves.len(), k);
        self.probability[id] = weight;
        for (slot, v) in self.values[id * k..(id + 1) * k].iter_mut().zip(moves) {
            *slot = v;
        }
    }
    pub fn weight(&self, id: usize) -> f64 {
        self.probability[id]
    }
    pub fn moves(&self, id: usize) -> &[[f64; 2]] {
        let k = self.actions.len();
        &self.values[id * k..(id + 1) * k]
    }
    pub fn hands(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.probability
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, w)| w > 0.)
    }
}
