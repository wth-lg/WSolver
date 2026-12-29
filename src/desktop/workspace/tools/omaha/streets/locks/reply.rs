use super::{Policy, SEAT, Values, cards, decimal, move_name, pct, shortcut};
use crate::desktop::paint::*;
use chop_solver::cards::Card;
use eframe::egui::*;
use wsolver::{
    equity::omaha::postflop::navigation::{Holding, Next, Position, PrizeNext, Step},
    pot_limit::Action,
};

struct Hand {
    cards: [Card; 4],
    share: f64,
    mix: Vec<f64>,
    prices: Option<Vec<f64>>,
}
struct Range {
    seat: usize,
    reach: f64,
    actions: Vec<String>,
    hands: Vec<Hand>,
}
impl Range {
    fn at<N, M: Values>(
        p: &Position<'_, N>,
        seat: usize,
        actions: &[(Action, f64)],
        hands: &[Holding<'_, M>],
    ) -> Self {
        Self {
            seat,
            reach: p.reach,
            actions: actions
                .iter()
                .map(|&(a, _)| move_name(a, seat, p))
                .collect(),
            hands: hands
                .iter()
                .map(|h| Hand {
                    cards: h.combo.cards,
                    share: h.share,
                    mix: h.policy.to_vec(),
                    prices: h.metrics.values().map(<[f64]>::to_vec),
                })
                .collect(),
        }
    }

    fn capture(version: &str, policy: Policy<'_>, line: &[Step]) -> Result<Self, String> {
        let deal = "The street ends here. The next decision depends on the card dealt.";
        let end = "This action ends the betting. There is no reply.";
        match policy {
            Policy::Chips(x) => {
                let p = x.replay(line).map_err(|e| format!("{version} · {e}"))?;
                match &p.next {
                    Next::Act {
                        seat,
                        actions,
                        hands,
                    } => Ok(Self::at(&p, *seat, actions, hands)),
                    Next::Deal(_) => Err(deal.into()),
                    _ => Err(end.into()),
                }
            }
            Policy::Prizes(x) => {
                let p = x.replay(line).map_err(|e| format!("{version} · {e}"))?;
                match &p.next {
                    PrizeNext::Act {
                        seat,
                        actions,
                        hands,
                    } => Ok(Self::at(&p, *seat, actions, hands)),
                    PrizeNext::Deal(_) => Err(deal.into()),
                    _ => Err(end.into()),
                }
            }
        }
    }
}

pub(super) struct Reply {
    pair: [Range; 2],
    index: usize,
    provisional: bool,
    after: String,
    unit: &'static str,
}

impl Reply {
    pub fn new(
        line: &[Step],
        policies: [Policy<'_>; 2],
        provisional: bool,
        after: String,
    ) -> Result<Self, String> {
        let a = Range::capture("Original", policies[0], line)?;
        let b = Range::capture("Locked", policies[1], line)?;
        if a.seat != b.seat
            || a.actions != b.actions
            || a.hands.is_empty()
            || !a
                .hands
                .iter()
                .map(|h| h.cards)
                .eq(b.hands.iter().map(|h| h.cards))
        {
            return Err("The same hands and actions are needed to compare replies.".into());
        }
        let pair = [a, b];
        let unit = match policies[0] {
            Policy::Chips(_) => "Net chips",
            Policy::Prizes(_) => "Prize change",
        };
        Ok(Self {
            pair,
            index: 0,
            provisional,
            after,
            unit,
        })
    }

    pub fn show(&mut self, ui: &Ui, r: Rect, odds: Option<super::lesson::Odds>) {
        let x = r.left();
        let y = r.top();
        let title = format!("After {}", self.after);
        heading(ui, pos2(x, y + 12.), &title, 21., TEXT);
        let pair = &self.pair;
        let n = pair[0].hands.len();
        let seat = SEAT[pair[0].seat];
        if self.provisional {
            right(ui, pos2(r.right(), y + 12.), "Provisional", 14., GOLD);
        }
        if n > 1 {
            let jump = if button(
                ui,
                rect(r.right() - 176., y + 50., 83., 34.),
                "Previous",
                None,
            ) || shortcut(ui, Key::ArrowLeft)
            {
                n - 1
            } else if button(
                ui,
                rect(r.right() - 85., y + 50., 85., 34.),
                "Next hand",
                None,
            ) || shortcut(ui, Key::ArrowRight)
            {
                1
            } else {
                0
            };
            if jump != 0 {
                self.index = (self.index + jump) % n;
                ui.ctx().request_discard("Next exact reply hand");
            }
        }
        let hands = pair.each_ref().map(|g| &g.hands[self.index]);
        let hand = hands[0].cards;
        let name = format!("{seat}  ·  {} of {n}", self.index + 1);
        cards(ui, pos2(x, y + 45.), 32., &hand, &[]);
        label(ui, pos2(x + 160., y + 67.), &name, 15., TEXT);
        let ends = [x + r.width() * 0.68, r.right()];
        let status = if self.provisional {
            "Provisional. "
        } else {
            ""
        };
        readout(ui, r.with_max_y(y + 99.), "Reply hand", || {
            format!("{status}{title}. {name}. {}.", card_names(&hand))
        });
        for (i, col) in ["Original", "Locked"].into_iter().enumerate() {
            right(
                ui,
                pos2(ends[i], y + 118.),
                col,
                14.,
                if i == 1 { MINT } else { TEXT },
            );
        }
        for (k, (name, numbers)) in [
            ("Chance of this line", pair.each_ref().map(|p| pct(p.reach))),
            ("Hand share here", hands.map(|h| pct(h.share))),
        ]
        .into_iter()
        .enumerate()
        {
            let cy = y + 144. + k as f32 * 23.;
            label(ui, pos2(x, cy), name, 14., MUTED);
            for (i, v) in numbers.iter().enumerate() {
                right(ui, pos2(ends[i], cy), v, 14., MUTED);
            }
            readout(
                ui,
                rect(x, cy - 10., r.width(), 20.),
                ("Reply reach", k),
                || format!("{name}. Original {}. Locked {}.", numbers[0], numbers[1]),
            );
        }

        for (a, action) in pair[0].actions.iter().enumerate() {
            let at = rect(x, y + 186. + 48. * a as f32, r.width(), 45.);
            if a % 2 == 0 {
                ui.painter().rect_filled(at, 7, WELL);
            }
            let top = at.top() + 13.;
            label(ui, pos2(x + 8., top), action, 15., TEXT);
            label(ui, pos2(x + 8., top + 19.), self.unit, 13., MUTED);
            let mix = hands.map(|h| {
                if h.share > 0. {
                    pct(h.mix[a])
                } else {
                    "No reach".to_owned()
                }
            });
            let prices = hands.map(|h| {
                h.prices
                    .as_ref()
                    .map_or_else(|| "No support".into(), |v| decimal(v[a], 5))
            });
            for (i, end) in ends.into_iter().enumerate() {
                right(
                    ui,
                    pos2(end, top),
                    &mix[i],
                    15.,
                    if i == 1 { MINT } else { TEXT },
                );
                right(ui, pos2(end, top + 19.), &prices[i], 13., MUTED);
            }
            readout(ui, at, ("Reply mix", a), || {
                format!(
                    "{action}. Original {}. {} {}. Locked {}. {} {}.",
                    mix[0], self.unit, prices[0], mix[1], self.unit, prices[1]
                )
            });
        }
        if let Some(odds) = odds
            && let Some(&[fold, call]) = hands[1].prices.as_deref()
        {
            let area = r
                .with_min_y(y + 295.)
                .with_max_y((r.bottom() - 56.).min(y + 462.));
            odds.show(ui, area, call - fold);
            return;
        }
        let hint = if hands.iter().any(|h| h.prices.is_none()) {
            "No support means the opponent never takes this line against this hand. There is no price to compare."
        } else if hands.iter().any(|h| h.share == 0.) {
            "This hand never plays to this point in one solve. Its prices assume it gets here anyway."
        } else {
            "The reply accounts for all hands that can make this move. Neither player can see the other’s cards."
        };
        let area = r.with_min_y(r.bottom() - 106.).with_max_y(r.bottom() - 48.);
        paragraph(ui, area, hint, MUTED);
        readout(ui, area, "Why this reply", || hint.to_owned());
    }
}
