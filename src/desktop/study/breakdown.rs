//! A read-only index into the acting player's live, EV-bearing hands.
//! Built when opened and discarded when the decision changes.
mod view;

use super::*;
use std::{cmp::Reverse, collections::BTreeMap};
use wsolver::equity::features::{self, Category, Detail};

struct Group {
    name: String,
    indices: Vec<usize>,
    share: f64,
    mix: Vec<f64>,
    ev: f64,
}

fn mix_ev(hand: &Hand) -> f64 {
    hand.frequency
        .iter()
        .zip(&hand.ev)
        .map(|(&p, &ev)| f64::from(p) * f64::from(ev))
        .sum()
}

impl Group {
    fn new(name: impl Into<String>, indices: Vec<usize>, node: &Decision) -> Self {
        let mut share = 0.;
        let mut ev = 0.;
        let mut mix = vec![0.; node.actions.len()];
        // deal_share already contains both reaches and all card removal.
        for &i in &indices {
            let hand = &node.hands[i];
            share += hand.deal_share;
            ev += hand.deal_share * mix_ev(hand);
            for (sum, &p) in mix.iter_mut().zip(&hand.frequency) {
                *sum += hand.deal_share * f64::from(p);
            }
        }
        for f in &mut mix {
            *f /= share;
        }
        Self {
            name: name.into(),
            indices,
            share,
            mix,
            ev: ev / share,
        }
    }
}

struct Section {
    title: &'static str,
    hint: &'static str,
    groups: Vec<Group>,
}

pub(super) struct Breakdown {
    sections: Vec<Section>,
    section: usize,
    group: usize,
    hand: usize,
    reveal: bool,
}

impl Breakdown {
    fn new(board: &[Card], node: &Decision, selected: usize, by_class: bool) -> Self {
        let mut made = BTreeMap::new();
        let mut types = BTreeMap::new();
        let mut draws = BTreeMap::new();
        for (i, hand) in node.hands.iter().enumerate() {
            let info = features::describe(board, hand.cards).expect("validated Study cards");
            let name = match info.category {
                Category::OnePair => "One pair",
                Category::ThreeOfAKind => "Three of a kind",
                _ => info.label(),
            };
            made.entry((Reverse(info.category), name))
                .or_insert_with(Vec::new)
                .push(i);
            if let Some(detail) = info.detail {
                let name = match detail {
                    Detail::PocketBetween => "Mid pocket pair",
                    Detail::BoardTrips => "Trips on board",
                    _ => info.label(),
                };
                types
                    .entry((Reverse(info.category), name))
                    .or_insert_with(Vec::new)
                    .push(i);
            }
            let d = info.draws;
            for (name, matches) in [
                ("Flush draw", d.flush != 0),
                ("Straight draw", d.straight != 0),
                ("Both draws", d.flush != 0 && d.straight != 0),
                ("Redraw", d.redraws != 0),
            ] {
                if matches {
                    draws.entry(name).or_insert_with(Vec::new).push(i);
                }
            }
        }
        let mut sections = vec![
            Section {
                title: "Made hands",
                hint: "Each shown hand counts once, by its best five cards.",
                groups: made
                    .into_iter()
                    .map(|((_, name), ids)| Group::new(name, ids, node))
                    .collect(),
            },
            Section {
                title: "Pairs & trips",
                hint: "One pair and three of a kind, split by how they formed.",
                groups: types
                    .into_iter()
                    .map(|((_, name), ids)| Group::new(name, ids, node))
                    .collect(),
            },
        ];
        if board.len() < 5 {
            sections.push(Section {
                title: "Draws",
                hint: "Next-card draws overlap. A hand can count in several rows.",
                groups: draws
                    .into_iter()
                    .map(|(name, ids)| Group::new(name, ids, node))
                    .collect(),
            });
        }
        sections.push(Section {
            title: "Grid classes",
            hint: "Each grid square groups hands by ranks and suitedness.",
            groups: node
                .cells
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.indices.is_empty())
                .map(|(i, cell)| Group::new(class(i), cell.indices.clone(), node))
                .collect(),
        });
        let mut view = Self {
            section: if by_class { sections.len() - 1 } else { 0 },
            sections,
            group: 0,
            hand: 0,
            reveal: true,
        };
        view.focus(selected);
        view
    }

    fn groups(&self) -> &[Group] {
        &self.sections[self.section].groups
    }

    fn focus(&mut self, selected: usize) {
        (self.group, self.hand) = self
            .groups()
            .iter()
            .enumerate()
            .find_map(|(i, g)| {
                g.indices
                    .iter()
                    .position(|&id| id == selected)
                    .map(|j| (i, j))
            })
            .unwrap_or_default();
        self.reveal = true;
    }
}

impl Session {
    pub(super) fn hand_groups(&mut self, ui: &Ui, grid: Rect, space: Rect) {
        let node = self.current();
        let by_class = view::shortcut(ui, space, node, &node.hands[self.selected]);
        if button(
            ui,
            rect(grid.left() + 150., grid.bottom() - 27., 113., 29.),
            "Hand groups",
            None,
        ) || by_class
        {
            self.breakdown = Some(Breakdown::new(
                &self.study.board,
                node,
                self.selected,
                by_class,
            ));
        }
        let Some(mut view) = self.breakdown.take() else {
            return;
        };
        let modal = Modal::new(Id::unique("hand groups"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(), |ui| view.show(ui, self));
        if modal.inner || modal.should_close() {
            ui.ctx().request_discard("Closed hand groups");
        } else {
            self.breakdown = Some(view);
        }
    }
}
