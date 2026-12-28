//! Project one chance read and up to four matching decisions on the same revision.
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use wsolver::{
    navigation::{Action, CompactSession},
    postflop::inspect::{Decision, Hand, Limits, Next, Position, Revision, Step},
};

pub(super) const MAX_CARDS: usize = 4;
const MOVES: usize = 16; // Live reader column limit.

#[derive(Default, Clone, Copy)]
pub(super) struct Mix {
    pub hands: usize,
    pub empty: Option<&'static str>,
    pub measured: f64,
    pub fallback: f64,
    action: [f64; MOVES],
}

impl Mix {
    fn include(&mut self, hand: &Hand, policy: &[f32]) {
        // Joint probability already includes card removal, chance and every earlier move.
        let w = hand.joint_probability;
        if hand.uniform_fallback {
            self.fallback += w;
        } else if w > 0. {
            self.hands += 1;
            self.measured += w;
            for (sum, &p) in self.action.iter_mut().zip(policy) {
                *sum += w * f64::from(p);
            }
        }
    }

    pub fn frequency(&self, i: usize) -> Option<f64> {
        (self.measured > 0.).then(|| self.action[i] / self.measured)
    }

    pub fn reach(&self) -> f64 {
        self.measured + self.fallback
    }
}

pub(super) struct Row {
    pub chance: f64,
    pub mixes: [Result<Mix, &'static str>; 2],
}

impl Row {
    pub fn total(rows: &[Self], lens: usize) -> Result<Mix, &'static str> {
        let mut total = Mix::default();
        for row in rows {
            let m = row.mixes[lens]?;
            total.hands += m.hands;
            total.measured += m.measured;
            total.fallback += m.fallback;
            for (sum, x) in total.action.iter_mut().zip(m.action) {
                *sum += x;
            }
        }
        Ok(total)
    }
}

// Keep the original position on screen. Only its public decision key crosses to the worker.
#[derive(PartialEq)]
pub(super) struct Key {
    player: usize,
    pot: f32,
    behind: [f32; 2],
    total: [f32; 2],
    street: [f32; 2],
    actions: Vec<Action>,
}

impl Key {
    pub fn new(p: &Position, d: &Decision) -> Self {
        Self {
            player: d.player,
            pot: p.pot,
            behind: p.behind,
            total: p.total,
            street: p.street,
            actions: d.actions().to_vec(),
        }
    }

    fn project(&self, p: &Position, hand: [u8; 2]) -> [Result<Mix, &'static str>; 2] {
        let Next::Decision(d) = &p.next else {
            return [Err("No matching decision"); 2];
        };
        // Ordered actions include exact street totals. With equal street payments
        // this also fixes the additional cost of each choice.
        if self != &Self::new(p, d) {
            return [Err("Different moves or prices"); 2];
        }
        let mut range = Mix::default();
        let mut exact = if hand.iter().any(|c| p.board.contains(c)) {
            Ok(Mix {
                empty: Some("In this hand"),
                ..Mix::default()
            })
        } else {
            Err("Hand missing")
        };
        for (h, policy) in d.hands() {
            if h.locked {
                return [Err("Locked decision"); 2];
            }
            range.include(h, policy);
            if h.cards == hand {
                let mut m = Mix::default();
                m.include(h, policy);
                if h.compatible_reach == 0. {
                    m.empty = Some("No compatible opponent");
                } else if h.own_reach == 0. {
                    m.empty = Some("Hand off path");
                }
                exact = Ok(m);
            }
        }
        [Ok(range), exact]
    }
}

pub(super) fn read(
    live: &CompactSession,
    revision: &Revision,
    mut line: Vec<Step>,
    cards: &[u8],
    hand: [u8; 2],
    key: Key,
    cancel: &AtomicBool,
) -> Result<Vec<Row>, &'static str> {
    let start = Instant::now();
    let budget = || {
        if cancel.load(Ordering::Relaxed) {
            return Err("Line report cancelled.");
        }
        let mut limits = Limits::default();
        let left = Duration::from_secs(2)
            .checked_sub(start.elapsed())
            .filter(|d| !d.is_zero())
            .ok_or("Line report timed out. Try fewer cards.")?;
        limits.max_time = limits.max_time.min(left);
        Ok(limits)
    };
    let deal = line
        .iter()
        .rposition(|s| matches!(s, Step::Deal(_)))
        .ok_or("Deal a turn or river first.")?;
    if !(1..=MAX_CARDS).contains(&cards.len()) || line[deal] != Step::Deal(cards[0]) {
        return Err("Keep the current card and select up to three others.");
    }
    let prefix = live.inspect(revision, &line[..deal], budget()?, cancel)?;
    let Next::Chance { cards: chances, .. } = prefix.next else {
        return Err("This line has no matching deal.");
    };
    let mut rows = Vec::with_capacity(cards.len());
    for (i, &card) in cards.iter().enumerate() {
        if card >= 52 || prefix.board.contains(&card) || cards[..i].contains(&card) {
            return Err("Choose distinct cards outside the earlier board.");
        }
        let chance = chances.iter().find(|(c, _)| *c == card).map_or(0., |x| x.1);
        let mixes = if chance == 0. {
            [Ok(Mix::default()); 2]
        } else {
            line[deal] = Step::Deal(card);
            let p = live.inspect(revision, &line, budget()?, cancel)?;
            key.project(&p, hand)
        };
        rows.push(Row { chance, mixes });
    }
    budget()?;
    Ok(rows)
}
