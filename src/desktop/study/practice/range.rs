//! One proposal per live class, priced against the current decision only.
mod grid;
mod view;

use super::*;

type Actions = [(String, Color32)];

#[derive(Clone, Copy)]
struct Play {
    first: usize,
    second: usize,
    percent: u8,
}

impl Play {
    fn pure(action: usize) -> Self {
        Self {
            first: action,
            second: action,
            percent: 100,
        }
    }

    fn weights(self) -> [(usize, f64); 2] {
        [
            (self.first, f64::from(self.percent) / 100.),
            (self.second, f64::from(100 - self.percent) / 100.),
        ]
    }
}

pub(super) struct Exercise {
    brush: Play,
    picks: Vec<Option<Play>>,
    selected: usize,
    // Live classes in grid order until submission, then by contribution to loss.
    order: Vec<usize>,
    costs: Option<Vec<f64>>,
}

fn unavailable(study: &Study, node: &Decision) -> Option<&'static str> {
    if !on_target(study) {
        Some(
            "This solve missed its target. Raise the round or time limit and solve again before scoring a range.",
        )
    } else if node.actions.len() < 2 {
        Some("This action is forced. Choose a decision with at least two actions in Study.")
    } else if node.missing_ev > 0. {
        Some(
            "Some live hands lack action EVs. Choose a different decision to score a complete range.",
        )
    } else if node.hands.is_empty() {
        Some("No live hands reach this decision. Choose an earlier action in Study.")
    } else {
        None
    }
}

// Maximize before grouping. Suits in one class may disagree.
fn cost(node: &Decision, class: usize, action: usize) -> f64 {
    node.cells[class]
        .indices
        .iter()
        .map(|&i| {
            let h = &node.hands[i];
            h.deal_share * (f64::from(h.best_ev()) - f64::from(h.ev[action]))
        })
        .sum()
}

impl Exercise {
    pub(super) fn new(node: &Decision) -> Self {
        let order: Vec<_> = node
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (!c.indices.is_empty()).then_some(i))
            .collect();
        Self {
            brush: Play::pure(0),
            picks: vec![None; node.cells.len()],
            selected: order.first().copied().unwrap_or_default(),
            order,
            costs: None,
        }
    }

    fn fill(&mut self) {
        for &i in &self.order {
            self.picks[i].get_or_insert(self.brush);
        }
    }

    fn proposed(&self, node: &Decision) -> Vec<f64> {
        let mut mix = vec![0.; node.actions.len()];
        for (pick, cell) in self.picks.iter().zip(&node.cells) {
            if let Some(play) = pick {
                for (a, weight) in play.weights() {
                    mix[a] += cell.deal_share * weight;
                }
            }
        }
        mix
    }

    fn submit(&mut self, node: &Decision) {
        let mut costs = vec![0.; node.cells.len()];
        for &i in &self.order {
            let Some(play) = self.picks[i] else { return };
            for (a, weight) in play.weights() {
                costs[i] += weight * cost(node, i, a);
            }
        }
        self.order.sort_by(|&a, &b| costs[b].total_cmp(&costs[a]));
        self.selected = self.order[0];
        self.costs = Some(costs);
    }
}

#[test]
fn one_class_can_lose_on_opposite_actions() {
    let study = crate::desktop::model::Setup {
        board: "Qs 9s 4d 2c 7s".into(),
        oop: "AsAd".into(),
        ip: "JsTs,JhTh:0.5".into(),
        line: vec!["bet:12".into()],
        ..Default::default()
    }
    .solve()
    .unwrap();
    let node = &study.decisions[study.entry];
    let mut exercise = Exercise::new(node);
    exercise.brush = Play {
        first: 0,
        second: 1,
        percent: 26,
    };
    exercise.fill();
    exercise.submit(node);
    // The flush gives up 24 by folding. The missed draw loses 12 by calling.
    let loss = exercise.costs.unwrap()[exercise.selected];
    assert!((loss - (2. * 24. * 0.26 + 12. * 0.74) / 3.).abs() < 1e-6);
}
