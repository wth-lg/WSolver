use super::*;
use crate::table::turn::Hand;

pub(super) struct Link {
    pub parent: usize,
    pub given_hand: f64,
}

/// One supported turn. Links follow that turn's private hand order.
pub(super) struct Branch<T> {
    pub card: Card,
    pub probability: f64,
    pub links: [Vec<Link>; 2],
    pub data: T,
}

/// Card distribution before either live player acts on the flop.
pub struct Distribution<T = ()> {
    pub(super) hands: [Vec<Hand>; 2],
    pub(super) branches: Vec<Branch<T>>,
    complete: bool,
}

impl<T> Distribution<T> {
    /// Retained branch data, in increasing card order.
    pub fn get(&self, card: Card) -> Option<&T> {
        self.branches
            .iter()
            .find(|b| b.card == card)
            .map(|b| &b.data)
    }

    pub fn hands(&self) -> [&[Hand]; 2] {
        self.hands.each_ref().map(Vec::as_slice)
    }
    /// True only for a request covering every card off the flop.
    pub fn complete(&self) -> bool {
        self.complete
    }
    pub fn cards(&self) -> impl ExactSizeIterator<Item = (Card, f64)> + '_ {
        self.branches.iter().map(|b| (b.card, b.probability))
    }
    /// Turn distribution after learning just this live player's pair.
    /// An unknown or impossible hand has no conditional distribution.
    pub fn given(&self, side: usize, combo: u16) -> Option<[f64; 52]> {
        let parent = self
            .hands
            .get(side)?
            .binary_search_by_key(&combo, |h| h.combo)
            .ok()?;
        let mut out = [0.; 52];
        for b in &self.branches {
            let links = &b.links[side];
            if let Ok(i) = links.binary_search_by_key(&parent, |l| l.parent) {
                out[b.card as usize] = links[i].given_hand;
            }
        }
        Some(out)
    }
}

impl Deal {
    /// Empty selects all 49 public cards off the flop. A nonempty list
    /// conditions the whole game, including its private ranges, on the
    /// turn belonging to this set. Reveal the actual turn only after betting.
    pub fn distribution(
        &self,
        cards: &[Card],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Distribution>, &'static str> {
        self.collect_turns(cards, pool, stop, |_| Ok(Some(())))
    }

    pub(super) fn collect_turns<T>(
        &self,
        cards: &[Card],
        pool: &ThreadPool,
        stop: &AtomicBool,
        mut build: impl FnMut(Chance) -> Result<Option<T>, &'static str>,
    ) -> Result<Option<Distribution<T>>, &'static str> {
        let ordered = if cards.is_empty() {
            (0..52).filter(|c| !self.flop.contains(c)).collect()
        } else {
            if cards.len() > 49 {
                return Err("Select at most 49 possible turn cards.");
            }
            let mut v = cards.to_vec();
            v.sort_unstable();
            if v.windows(2).any(|p| p[0] == p[1])
                || v.iter().any(|c| *c >= 52 || self.flop.contains(c))
            {
                return Err("Select different turn cards outside the flop.");
            }
            v
        };
        let complete = ordered.len() == 49;
        let mut branches = Vec::with_capacity(ordered.len());
        let mut joint = [vec![0.; 1326], vec![0.; 1326]];
        let mut total = 0.;
        for card in ordered {
            let Some(draw) = self.turn(card, pool, stop)? else {
                return Ok(None);
            };
            let Draw::Live { mass, chance } = draw else {
                continue;
            };
            total += mass;
            let links: [Vec<Link>; 2] = std::array::from_fn(|s| {
                chance.hands()[s]
                    .iter()
                    .map(|h| {
                        let parent = h.combo as usize;
                        let given_hand = h.probability * mass;
                        joint[s][parent] += given_hand;
                        Link { parent, given_hand }
                    })
                    .collect()
            });
            let Some(data) = build(*chance)? else {
                return Ok(None);
            };
            branches.push(Branch {
                card,
                probability: mass,
                links,
                data,
            });
        }
        if !total.is_normal() {
            return Err("The selected turns leave no legal private deals.");
        }
        let hands = std::array::from_fn(|side| {
            let mut packed = Vec::new();
            let mut position = vec![usize::MAX; 1326];
            for (id, &p) in joint[side].iter().enumerate() {
                if p > 0. {
                    position[id] = packed.len();
                    packed.push(Hand {
                        combo: id as u16,
                        probability: p / total,
                        weight: self.rows[self.seats[side]][id],
                        cards: combo_cards(id),
                    });
                }
            }
            for b in &mut branches {
                for link in &mut b.links[side] {
                    link.given_hand /= joint[side][link.parent];
                    link.parent = position[link.parent];
                }
            }
            packed
        });
        for b in &mut branches {
            b.probability /= total;
            if b.links
                .iter()
                .flatten()
                .any(|l| l.parent == usize::MAX || !l.given_hand.is_normal())
            {
                return Err("A conditional turn probability is too small to represent.");
            }
        }
        Ok(Some(Distribution {
            hands,
            branches,
            complete,
        }))
    }
}
