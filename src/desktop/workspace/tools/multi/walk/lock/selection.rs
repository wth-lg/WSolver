use super::*;
use crate::desktop::model::{class, class_index};
use wsolver::equity::features;

pub(super) struct Selection {
    pub title: String,
    pub hands: String,
    pub count: usize,
    pub skipped: usize,
    pub rates: Option<Vec<f64>>,
    pub mass: f64,
}

impl Selection {
    fn collect(
        title: String,
        a: &Analysis,
        match_hand: impl Fn([Card; 2]) -> bool,
        selector: Option<String>,
    ) -> Self {
        let d = &a.decision;
        let mut count = 0;
        let mut skipped = 0;
        let mut rates = vec![0.; d.hands[0].policy.len()];
        let mut mass = 0.;
        let mut hands = String::new();
        for h in d.hands.iter().filter(|h| match_hand(h.cards)) {
            if h.lock.is_some() {
                skipped += 1;
                continue;
            }
            if count > 0 {
                hands.push(',');
            }
            for c in h.cards {
                hands.push_str(&card_name(c));
            }
            count += 1;
            if let Some(w) = h.share {
                mass += w;
                for (p, r) in rates.iter_mut().zip(&h.policy) {
                    *p += w * r;
                }
            }
        }
        if skipped == 0
            && let Some(key) = selector
        {
            hands = key;
        }
        let rates = (mass > 0.).then(|| {
            for p in &mut rates {
                *p = (*p / mass).min(1.);
            }
            rates
        });
        Self {
            title,
            hands,
            count,
            skipped,
            rates,
            mass: if count == d.hands.len() && mass > 0. {
                1.
            } else {
                mass
            },
        }
    }

    pub fn options(a: &Analysis, step: &Step, hand: Option<usize>) -> Vec<Self> {
        let mut list = Vec::with_capacity(4);
        if let Some(i) = hand {
            let cards = a.decision.hands[i].cards;
            list.push(Self::collect("This hand".into(), a, |c| c == cards, None));
            let index = class_index(cards);
            list.push(Self::collect(
                class(index),
                a,
                |c| class_index(c) == index,
                Some(class(index)),
            ));
            if let Ok(made) = features::describe(&step.board, cards) {
                let name = made.label();
                let short = match name {
                    "Pocket pair between board ranks" => "Mid pocket pair",
                    "Three of a kind on board" => "Board trips",
                    "Four of a kind" => "Quads",
                    _ => name,
                };
                list.push(Self::collect(
                    short.into(),
                    a,
                    |c| features::describe(&step.board, c).is_ok_and(|v| v.label() == name),
                    None,
                ));
            }
        }
        list.push(Self::collect(
            "All hands".into(),
            a,
            |_| true,
            Some("all".into()),
        ));
        list
    }
}
