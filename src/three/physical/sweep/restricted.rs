use super::Play;
use crate::three::physical::lock::Entry;

/// Disjoint solver partitions use relative indices but the sparse rules
/// are keyed by absolute first cells. Split the two together, even when
/// one partition contains several cards or several river branches.
pub(super) struct Restricted<'a, P> {
    pub play: P,
    pub offset: usize,
    pub rows: &'a [Entry],
}

impl<P: Play> Play for Restricted<'_, P> {
    const LEARN: bool = P::LEARN;

    fn split(self, n: usize) -> (Self, Self) {
        let cut = self.offset + n;
        let (left, right) = self.play.split(n);
        let (a, b) = self
            .rows
            .split_at(self.rows.partition_point(|r| r.first < cut));
        (
            Self {
                play: left,
                offset: self.offset,
                rows: a,
            },
            Self {
                play: right,
                offset: cut,
                rows: b,
            },
        )
    }

    fn policy(&self, hands: usize, out: &mut [f64]) {
        self.play.policy(hands, out);
        for e in self.rows {
            e.distribute(self.offset, out);
        }
    }

    fn restrictions(&self) -> (usize, &[Entry]) {
        (self.offset, self.rows)
    }

    fn update(self, own: &[f64], policy: &[f64], actions: &[f64], node: &[f64]) {
        self.play.update(own, policy, actions, node);
    }
}
