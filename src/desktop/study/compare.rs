//! Deal shares are the marginals on this line. A group only filters the lists.
mod blockers;
mod graph;
mod view;
use super::*;
use chop_solver::{cards::card_name, range::Combo};
use std::collections::BTreeMap;
use wsolver::{
    equity::features::{self, Category},
    navigation::distribution::Distribution,
};

const SEAT: [&str; 2] = ["OOP", "IP"];
const COLOR: [Color32; 2] = [MINT, GOLD];

struct Holding {
    combo: Combo,
    name: String,
    share: f64,
    made: features::Hand,
}

/// Same rank, class, single-card and exact-hand search in both comparison views.
pub(super) struct HandQuery(String);

impl HandQuery {
    pub(super) fn new(input: &str) -> Self {
        let text: String = input
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, '\u{fe0e}' | '\u{fe0f}'))
            .map(|c| match c.to_ascii_lowercase() {
                '♣' => 'c',
                '♦' => 'd',
                '♥' => 'h',
                '♠' => 's',
                lower @ ('c' | 'd' | 'h' | 's' | 'o') => lower,
                _ => c.to_ascii_uppercase(),
            })
            .collect();
        Self(text.replace("10", "T"))
    }

    pub(super) fn matches(&self, name: &str) -> bool {
        let [r, s, t, u] = *name.as_bytes() else {
            return false;
        };
        let pair = |a: u8, b: u8| (a == r && b == t) || (a == t && b == r);
        match self.0.as_bytes() {
            [] => true,
            &[a] => a == r || a == t,
            &[a, b] => pair(a, b) || (a == r && b == s) || (a == t && b == u),
            &[a, b, suffix] => r != t && pair(a, b) && suffix == if s == u { b's' } else { b'o' },
            &[a, b, c, d] => [a, b, c, d] == [r, s, t, u] || [a, b, c, d] == [t, u, r, s],
            _ => false,
        }
    }
}

#[derive(Default)]
struct Group {
    label: &'static str,
    indices: [Vec<usize>; 2],
    share: [f64; 2],
}

impl Group {
    fn add(&mut self, seat: usize, i: usize, share: f64) {
        self.indices[seat].push(i);
        self.share[seat] += share;
    }
}

struct Focus {
    seat: usize,
    index: usize,
    blocked: Vec<usize>,
    mix: Vec<f64>,
    shift: Option<(String, f64, f64)>,
    grid_index: Option<usize>,
}

pub(super) struct Comparison {
    pair: Option<blockers::Pair>,
    return_to_pair: bool,
    graph: graph::Graph,
    show_graph: bool,
    opened_hands: bool,
    actor: usize,
    hands: [Vec<Holding>; 2],
    groups: Vec<Group>,
    group: usize,
    query: String,
    shown: [Vec<usize>; 2],
    focus: Focus,
}

fn distribution(study: &Study, index: usize) -> Result<Distribution<'_>, String> {
    study
        .solved
        .distribution(index)?
        .ok_or_else(|| "No legal deals reach this decision.".into())
}

impl Comparison {
    fn new(ctx: &Context, study: &Study, index: usize) -> Result<Self, String> {
        let deals = distribution(study, index)?;
        let actor = deals.decision.player;
        let mut hands = [Vec::new(), Vec::new()];
        let mut all = Group {
            label: "All hands",
            ..Default::default()
        };
        let mut groups = BTreeMap::<Category, Group>::new();
        for (seat, side) in hands.iter_mut().enumerate() {
            for hand in deals.hands[seat].iter().filter(|h| h.probability > 0.) {
                let cards = hand.combo.cards;
                side.push(Holding {
                    combo: hand.combo,
                    name: cards.map(card_name).concat(),
                    share: hand.probability,
                    made: features::describe(&study.board, cards)?,
                });
            }
            side.sort_by(|a, b| b.share.total_cmp(&a.share));
            for (i, hand) in side.iter().enumerate() {
                let group = groups.entry(hand.made.category).or_default();
                group.label = match hand.made.category {
                    Category::OnePair => "One pair",
                    Category::ThreeOfAKind => "Three of a kind",
                    _ => hand.made.label(),
                };
                // Each marginal already includes all earlier actions and blockers.
                group.add(seat, i, hand.share);
                all.add(seat, i, hand.share);
            }
        }
        // Start with a common opposing holding that actually removes a hand.
        let mut used = [false; 52];
        for hand in &hands[actor] {
            for card in hand.combo.cards {
                used[card as usize] = true;
            }
        }
        let other = 1 - actor;
        let first = hands[other]
            .iter()
            .position(|h| h.combo.cards.iter().any(|&c| used[c as usize]))
            .unwrap_or(0);
        let focus = Focus::new(&deals, &study.decisions[index], &hands, other, first)?;
        let shown = all.indices.clone();
        let groups = std::iter::once(all)
            .chain(groups.into_values().rev())
            .collect();
        Ok(Self {
            pair: None,
            return_to_pair: false,
            graph: graph::Graph::start(ctx, study, index, actor),
            show_graph: true,
            opened_hands: false,
            actor,
            hands,
            groups,
            group: 0,
            query: String::new(),
            shown,
            focus,
        })
    }
}

impl Focus {
    fn new(
        deals: &Distribution<'_>,
        node: &Decision,
        hands: &[Vec<Holding>; 2],
        seat: usize,
        index: usize,
    ) -> Result<Self, String> {
        let combo = hands[seat][index].combo;
        let blocked = hands[1 - seat]
            .iter()
            .enumerate()
            .filter_map(|(i, h)| combo.overlaps(&h.combo).then_some(i))
            .collect();
        let mut grid_index = None;
        let mut shift = None;
        let mix = if seat == deals.decision.player {
            // Study omits hands with unavailable EVs. Native row indices can differ.
            grid_index = node.hands.iter().position(|h| h.cards == combo.cards);
            grid_index.map_or_else(Vec::new, |i| {
                node.hands[i]
                    .frequency
                    .iter()
                    .copied()
                    .map(f64::from)
                    .collect()
            })
        } else {
            // Fixing one seat leaves only the actor's own reach among
            // compatible hands. Find one hand whose share increases most.
            let live = deals.hands[1 - seat]
                .iter()
                .filter(|h| h.probability > 0. && !h.combo.overlaps(&combo));
            let total: f64 = live.clone().map(|h| h.reach).sum();
            let gain =
                |h: &wsolver::navigation::distribution::Hand| h.reach / total - h.probability;
            shift = live.max_by(|a, b| gain(a).total_cmp(&gain(b))).map(|h| {
                (
                    h.combo.cards.map(card_name).concat(),
                    h.probability,
                    h.reach / total,
                )
            });
            deals
                .actions_given(combo.cards)
                .ok_or("This holding cannot reach the decision.")?
                .into_iter()
                .map(|a| a.probability)
                .collect()
        };
        Ok(Self {
            seat,
            index,
            blocked,
            mix,
            grid_index,
            shift,
        })
    }
}

impl Session {
    pub(super) fn compare(&mut self, ui: &Ui, r: Rect) {
        let node = &self.study.decisions[self.node];
        let opened = node.line_probability > 0.
            && button(
                ui,
                rect(r.left(), r.bottom() - 27., 142., 29.),
                "Compare ranges",
                None,
            );
        if opened {
            self.comparison = Some(Comparison::new(ui.ctx(), &self.study, self.node));
        }
        let Some(state) = self.comparison.as_mut() else {
            return;
        };
        // Holding Escape after leaving the blocker details must keep the hand list open.
        ui.input_mut(|input| {
            input.events.retain(|e| {
                !matches!(
                    e,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            });
        });
        let response = Modal::new(Id::unique("compare ranges"))
            .backdrop_color(Color32::from_black_alpha(184))
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(24)
                    .corner_radius(18)
                    .stroke(Stroke::new(1., LINE)),
            )
            .show(ui.ctx(), |ui| {
                let (_, area) = ui.allocate_space(vec2(918., 572.));
                let mut jump = None;
                match state {
                    Ok(view) => match view.show(ui, area, &self.study, self.node) {
                        Ok(index) => jump = index,
                        Err(message) => *state = Err(message),
                    },
                    Err(message) => paragraph(ui, area, message, CORAL),
                }
                let close = button(
                    ui,
                    rect(area.left(), area.bottom() - 37., 108., 37.),
                    "Close",
                    None,
                );
                (jump, close)
            });
        let (jump, close) = response.inner;
        if close || response.should_close() || jump.is_some() {
            if let Some(index) = jump {
                self.selected = index;
            }
            self.comparison = None;
            ui.ctx().request_discard("Closed range comparison");
        }
    }
}
