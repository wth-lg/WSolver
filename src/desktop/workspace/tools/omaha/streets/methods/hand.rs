use super::super::{
    super::report::pct,
    Solved, cards, decimal,
    training::Training,
    view::{Policy, SEAT, Values, View, move_name, signed},
};
use crate::desktop::paint::*;
use chop_solver::cards::Card;
use eframe::egui::*;
use wsolver::{
    equity::omaha::postflop::navigation::{Holding, Next, Position, PrizeNext},
    pot_limit::Action,
};

#[derive(Clone)]
pub(super) struct Key {
    pub node: usize,
    pub hand: [Card; 4],
    pub board: Vec<Card>,
}

pub(super) struct Profile {
    played: Option<Vec<f64>>,
    values: Option<Vec<f64>>,
}

impl Profile {
    pub fn new(policy: &[f64], reached: bool, values: Option<&[f64]>) -> Self {
        // A hand can have opposing support even if its owner never plays
        // this line. In that case its conditional action values still exist.
        Self {
            played: reached.then(|| policy.to_vec()),
            values: values.map(<[f64]>::to_vec),
        }
    }
}

pub(in super::super) struct Decision {
    pub(super) key: Key,
    seat: usize,
    actions: Vec<String>,
    original: Profile,
    prizes: bool,
}

impl Decision {
    pub fn capture(view: &View, solved: &Solved) -> Option<Self> {
        let (line, index) = view.location();
        match solved.policy(view.chips) {
            Policy::Chips(x) => {
                let p = x.replay(line).ok()?;
                let Next::Act {
                    seat,
                    actions,
                    hands,
                } = &p.next
                else {
                    return None;
                };
                Some(Self::at(solved, &p, *seat, actions, hands.get(index)?))
            }
            Policy::Prizes(x) => {
                let p = x.replay(line).ok()?;
                let PrizeNext::Act {
                    seat,
                    actions,
                    hands,
                } = &p.next
                else {
                    return None;
                };
                Some(Self::at(solved, &p, *seat, actions, hands.get(index)?))
            }
        }
    }

    fn at<N, M: Values>(
        solved: &Solved,
        p: &Position<'_, N>,
        seat: usize,
        actions: &[(Action, f64)],
        holding: &Holding<'_, M>,
    ) -> Self {
        let board = solved.visible(p.board, &mut [0; 5]).to_vec();
        Self {
            key: Key {
                node: p.node,
                board,
                hand: holding.combo.cards,
            },
            seat,
            actions: actions
                .iter()
                .map(|&(a, _)| move_name(a, seat, p))
                .collect(),
            original: Profile::new(holding.policy, holding.share > 0., holding.metrics.values()),
            prizes: M::PRIZES,
        }
    }

    pub(super) fn close_mix(&self, other: &Profile, pot: u32) -> bool {
        if self.prizes || self.actions.len() != 2 {
            return false;
        }
        let close = |p: &Profile| {
            p.values
                .as_ref()
                .is_some_and(|v| (v[1] - v[0]).abs() <= 1e-5 * f64::from(pot))
        };
        close(&self.original)
            && close(other)
            && self
                .original
                .played
                .as_ref()
                .zip(other.played.as_ref())
                .is_some_and(|(a, b)| (a[0] - b[0]).abs() >= 0.01)
    }

    pub(super) fn show(&self, ui: &Ui, r: Rect, name: &str, original: Training, other: &Profile) {
        let x = r.left();
        let y = r.top();
        let [a, b] = [x, x + r.width() * 0.47];
        let title = format!("{} hand", SEAT[self.seat]);
        let w = ((r.width() - 62.) / 9.).min(32.);
        for (x, title, hand) in [
            (a, title.as_str(), &self.key.hand[..]),
            (b, "Board", &self.key.board[..]),
        ] {
            label(ui, pos2(x, y + 8.), title, 13., MUTED);
            cards(ui, pos2(x, y + 24.), w, hand, &[]);
        }
        let header = y + 41. + 1.36 * w;
        let ends = [x + 0.71 * r.width(), r.right()];
        label(ui, pos2(x, header), "Play frequency", 14., MUTED);
        let mode = match original.order {
            wsolver::equity::omaha::postflop::navigation::UpdateOrder::Alternating => "Alt",
            wsolver::equity::omaha::postflop::navigation::UpdateOrder::Simultaneous => "Sim",
        };
        let method = crate::desktop::model::schedule_name(original.method.schedule());
        right(
            ui,
            pos2(ends[0], header),
            format!("Original · {method} · {mode}"),
            13.,
            TEXT,
        );
        let original = original.summary();
        right(ui, pos2(ends[1], header), name, 14., MINT);
        readout(ui, r.with_max_y(header + 12.), "Compared hand", || {
            format!(
                "{title}. {}. Board {}. Original method {original}. Compared with {name}.",
                card_names(&self.key.hand),
                card_names(&self.key.board)
            )
        });
        let unreachable = self.original.played.is_none() || other.played.is_none();
        let top = header + 15.;
        let bottom = r.bottom() - if unreachable { 22. } else { 0. };
        let stride = ((bottom - top) / self.actions.len() as f32).min(61.);
        let unit = if self.prizes {
            "Prize change"
        } else {
            "Net EV in chips"
        };
        for (i, action) in self.actions.iter().enumerate() {
            let zone = rect(x, top + i as f32 * stride, r.width(), stride);
            let mid = zone.center().y;
            ui.painter()
                .hline(r.x_range(), zone.top(), Stroke::new(1., LINE));
            heading(ui, pos2(x, mid - 9.), action, 14., TEXT);
            label(ui, pos2(x, mid + 9.), unit, 13., MUTED);
            let show = |p: &Profile, end: f32, color: Color32| {
                let freq = p
                    .played
                    .as_ref()
                    .map_or_else(|| "—".to_owned(), |a| pct(a[i]));
                let price = p.values.as_ref().map_or_else(
                    || "—".to_owned(),
                    |a| {
                        if self.prizes {
                            signed(a[i])
                        } else {
                            decimal(a[i], 4)
                        }
                    },
                );
                right(ui, pos2(end, mid - 9.), &freq, 15., color);
                right(ui, pos2(end, mid + 9.), &price, 14., MUTED);
                (freq, price)
            };
            let (f1, v1) = show(&self.original, ends[0], TEXT);
            let (f2, v2) = show(other, ends[1], MINT);
            readout(ui, zone, ("Omaha action comparison", i), || {
                format!("{action}. Original {f1}. {unit} {v1}. {name} {f2}. {unit} {v2}.")
            });
        }
        if unreachable {
            let note = "A dash marks an unreached hand or unavailable value.";
            label(ui, pos2(x, r.bottom() - 9.), note, 13., GOLD);
            readout(ui, r.with_min_y(bottom), "Omaha missing values", || {
                note.to_owned()
            });
        }
    }
}
