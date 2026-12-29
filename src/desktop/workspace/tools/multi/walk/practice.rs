use super::*;
use std::hash::{BuildHasher, RandomState};

pub(super) struct Quiz {
    hand: usize,
    answer: Option<usize>,
    only: bool,
}

pub(super) enum View {
    Stay,
    Range,
    Inspect(usize),
}

fn number(ui: &Ui, key: Key) -> bool {
    ui.is_enabled()
        && !ui.ctx().text_edit_focused()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|i| {
            i.focused
                && i.events.iter().any(|e| {
                    matches!(e,Event::Key{
            key:k,pressed:true,repeat:false,modifiers,..} if *k==key && modifiers.is_none())
                })
                && i.consume_key(Modifiers::NONE, key)
        })
}

impl Quiz {
    pub fn available(a: &Analysis) -> bool {
        a.decision
            .hands
            .iter()
            .zip(&a.prices)
            .any(|(h, p)| h.lock.is_none() && h.share.is_some_and(|v| v > 0.) && p.is_some())
    }

    pub fn draw(a: &Analysis) -> Option<Self> {
        let unit = (RandomState::new().hash_one(()) >> 11) as f64 / (1u64 << 53) as f64;
        Self::pick(a, unit)
    }

    fn pick(a: &Analysis, unit: f64) -> Option<Self> {
        let live = a
            .decision
            .hands
            .iter()
            .zip(&a.prices)
            .enumerate()
            .filter_map(|(i, (h, p))| {
                let w = h.share?;
                (h.lock.is_none() && w > 0. && p.is_some()).then_some((i, w))
            });
        let count = live.clone().count();
        let mut left = unit * live.clone().map(|(_, w)| w).sum::<f64>();
        let mut hand = None;
        for (i, w) in live {
            hand = Some(i);
            if left < w {
                break;
            }
            left -= w;
        }
        Some(Self {
            hand: hand?,
            answer: None,
            only: count == 1,
        })
    }

    pub fn show(&mut self, ui: &Ui, r: Rect, n: Node<'_>, a: &Analysis) -> View {
        let h = &a.decision.hands[self.hand];
        let x = r.left();
        let y = r.top();
        if button(
            ui,
            rect(r.right() - 142., y, 142., 35.),
            "Exit practice",
            None,
        ) {
            return View::Range;
        }
        let title = format!("Practice    ·    Seat {}", a.decision.seat + 1);
        heading(ui, pos2(x, y + 16.), &title, 21., TEXT);
        for (i, c) in h.cards.iter().enumerate() {
            card(ui, rect(x + i as f32 * 56., y + 53., 50., 69.), *c);
        }
        let (prompt, hint) = if self.answer.is_some() {
            ("How your move compares", "What if only this move changed?")
        } else {
            (
                "What would you do?",
                if a.decision.hands.iter().any(|h| h.lock.is_some()) {
                    "Practice draws only hands without a lock here."
                } else if self.only {
                    "Only this hand reaches the decision."
                } else {
                    "Hands are drawn by how often they get here."
                },
            )
        };
        heading(ui, pos2(x + 130., y + 73.), prompt, 19., TEXT);
        label(ui, pos2(x + 130., y + 103.), hint, 14., MUTED);
        let info = r.with_max_y(y + 128.).with_max_x(r.right() - 146.);
        readout(ui, info, "your cards", || {
            format!("{title}. {}. {prompt} {hint}", card_names(&h.cards))
        });

        let rest = r.with_min_y(y + 142.);
        if let Some(i) = self.answer {
            feedback(ui, rest.with_max_y(r.bottom() - 65.), n, a, self.hand, i);
            let next = if self.only { "Try again" } else { "Deal again" };
            if button(
                ui,
                rect(r.right() - 146., r.bottom() - 40., 146., 40.),
                next,
                Some(MINT),
            ) {
                if let Some(q) = Self::draw(a) {
                    *self = q;
                }
                ui.ctx().request_discard("Deal a new question");
            }
            if button(
                ui,
                rect(x, r.bottom() - 40., 162., 40.),
                "Review this hand",
                None,
            ) {
                return View::Inspect(self.hand);
            }
        } else {
            let keys = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
            ];
            let step = ((rest.height() - 54.) / n.choices().len() as f32).min(72.);
            for (i, (action, child)) in n.choices().enumerate() {
                let b = rect(x, rest.top() + step * i as f32, r.width(), step - 7.);
                let name = format!("{}    ·    {}", i + 1, decision::name(action, n, child));
                if button(ui, b, &name, None) || keys.get(i).is_some_and(|k| number(ui, *k)) {
                    self.answer = Some(i);
                    ui.ctx().request_discard("Show the move comparison");
                    break;
                }
            }
            let help = "Choose a move or press its number to see your result.";
            label(ui, pos2(x, r.bottom() - 20.), help, 14., MUTED);
            readout(ui, rest.with_min_y(r.bottom() - 40.), "controls", || {
                help.into()
            });
        }
        View::Stay
    }
}

fn feedback(ui: &Ui, r: Rect, n: Node<'_>, a: &Analysis, hand: usize, chosen: usize) {
    let p = a.prices[hand].as_ref().unwrap();
    let h = &a.decision.hands[hand];
    let best = (0..p.after.len())
        .max_by(|&x, &y| p.after[x].total_cmp(&p.after[y]))
        .unwrap();
    let gap = (p.after[best] - p.after[chosen]) / 100.;
    let title = if gap == 0. {
        "Your choice has the highest net value.".into()
    } else if gap < 0.0005 {
        "Within 0.0005 bb of the highest value.".into()
    } else {
        format!(
            "{} bb below the highest value",
            net_bb(gap).trim_start_matches('+')
        )
    };
    heading(ui, pos2(r.left(), r.top() + 16.), &title, 18., MINT);
    readout(ui, r.with_max_y(r.top() + 34.), "difference", || {
        title.clone()
    });
    for (j, (caption, i)) in [("You chose", chosen), ("Highest net", best)]
        .into_iter()
        .enumerate()
    {
        if j == 1 && best == chosen {
            continue;
        }
        let row = rect(r.left(), r.top() + 48. + j as f32 * 61., r.width(), 54.);
        ui.painter().rect_filled(row, 7, WELL);
        let (action, child) = n.choices().nth(i).unwrap();
        let name = decision::name(action, n, child);
        let at = |f: f32| pos2(row.left() + row.width() * f, row.center().y);
        let value = net_bb(p.after[i] / 100.);
        label(ui, at(0.02), caption, 14., MUTED);
        heading(ui, at(0.23), &name, 15., TEXT);
        right(ui, at(0.73), frequency(h.policy[i]), 14., BLUE);
        right(ui, at(0.98), format!("{value} bb"), 15., TEXT);
        readout(ui, row, ("advice", j), || {
            format!(
                "{caption} {name}. Played {}. Net {value} bb.",
                crate::desktop::deal::frequency(h.policy[i])
            )
        });
    }
    let why = "The percentages show how often the strategy plays each move with your cards. Net is measured from the start with later play fixed. Mixed moves can be close. An unfinished solve can leave gaps.";
    let area = r.with_min_y(r.top() + 186.);
    paragraph(ui, area, why, MUTED);
    readout(ui, area, "explain", || why.into());
}
