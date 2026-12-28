//! Charge the line headers and board slots up front, then only positive-share
//! hands and their action columns. If one fails, release the whole line.
use super::{Board, Collector, Entry, Move, Rows, Unavailable};
use crate::navigation::{Decision, distribution::Distribution};
use chop_solver::solve::ComboReport;

impl Collector {
    pub fn prepare(&mut self, decisions: &[Decision], picks: usize) {
        let headers = decisions.len() * size_of::<Rows>();
        if headers > self.limit {
            return;
        }
        self.bytes = headers;
        self.lines = Vec::with_capacity(decisions.len());
        for d in decisions {
            let bytes = picks * size_of::<Board>();
            self.lines.push(if d.choices.len() < 2 {
                Err(Unavailable::Forced)
            } else if bytes > self.limit - self.bytes {
                Err(Unavailable::MemoryLimit)
            } else {
                self.bytes += bytes;
                Ok(Vec::with_capacity(picks))
            });
        }
    }

    pub fn record(
        &mut self,
        line: usize,
        index: usize,
        chance: f64,
        combos: &[ComboReport],
        dist: Distribution<'_>,
    ) {
        let Some(rows) = self.lines.get_mut(line) else {
            return;
        };
        let Ok(boards) = rows else { return };
        match Board::capture(index, chance, combos, dist, self.limit - self.bytes) {
            Ok(board) => {
                self.bytes += board.bytes();
                let at = boards.partition_point(|b| b.mass <= board.mass);
                boards.insert(at, board);
            }
            Err(error) => {
                // Discard the entire line, including any previously captured boards.
                self.bytes -= boards.capacity() * size_of::<Board>()
                    + boards.iter().map(Board::bytes).sum::<usize>();
                *rows = Err(error);
            }
        }
    }
}

impl Board {
    fn bytes(&self) -> usize {
        self.hands.capacity() * size_of::<Entry>() + self.moves.capacity() * size_of::<Move>()
    }

    fn capture(
        index: usize,
        chance: f64,
        combos: &[ComboReport],
        mut dist: Distribution<'_>,
        available: usize,
    ) -> Result<Self, Unavailable> {
        let node = dist.decision;
        let hands = std::mem::take(&mut dist.hands[node.player]);
        let n = hands.iter().filter(|h| h.probability > 0.).count();
        let width = node.choices.len();
        let invalid = Unavailable::MissingValues { board: index };
        if hands.len() != combos.len() || n == 0 {
            return Err(invalid);
        }
        // At most 1,326 private pairs and one column per legal tree action.
        if n * (size_of::<Entry>() + width * size_of::<Move>()) > available {
            return Err(Unavailable::MemoryLimit);
        }
        let mut entries = Vec::with_capacity(n);
        let mut moves = Vec::with_capacity(n * width);
        for (hand, combo) in hands.into_iter().zip(combos) {
            if hand.probability == 0. {
                continue;
            }
            if !(hand.probability > 0. && hand.probability.is_finite())
                || combo.strategy.len() != width
                || combo.ev.len() != width
            {
                return Err(invalid);
            }
            entries.push(Entry {
                hand,
                offset: moves.len(),
            });
            for (&frequency, value) in combo.strategy.iter().zip(&combo.ev) {
                if !(0.0..=1.).contains(&frequency) {
                    return Err(invalid);
                }
                let ev = value.filter(|v| v.is_finite()).ok_or(invalid)?;
                moves.push(Move { frequency, ev });
            }
        }
        entries.sort_unstable_by(|a, b| {
            a.hand
                .probability
                .total_cmp(&b.hand.probability)
                .then_with(|| a.hand.combo.cards.cmp(&b.hand.combo.cards))
        });
        Ok(Self {
            index,
            mass: chance * dist.probability,
            hands: entries,
            moves,
        })
    }
}
