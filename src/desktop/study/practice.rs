mod table;

use super::*;
use std::hash::{BuildHasher, RandomState};
use wsolver::{Stop, navigation::Kind};

// Coaching tolerance only. Totals include the full loss of every graded answer.
const CLOSE: f32 = 0.01;

#[derive(Default)]
pub(super) struct Practice {
    deal: Option<Deal>,
    typing: bool,
    answered: usize,
    graded: usize,
    loss: f64,
    // A hand index is meaningful only within its original decision.
    miss: Option<(usize, usize)>,
}

#[derive(Clone, Copy)]
struct Deal {
    hand: usize,
    choice: Option<usize>,
}

fn sample(hands: &[Hand], fraction: f64) -> Option<usize> {
    let live = hands
        .iter()
        .enumerate()
        .filter(|(_, h)| h.deal_share.is_finite() && h.deal_share > 0.);
    let total: f64 = live.clone().map(|(_, h)| h.deal_share).sum();
    let point = fraction * total;
    let mut cumulative = 0.;
    for (i, h) in live {
        cumulative += h.deal_share;
        if point < cumulative {
            return Some(i);
        }
    }
    None
}

impl Practice {
    pub(super) fn active(&self) -> bool {
        self.deal.is_some()
    }

    pub(super) fn toggle(&mut self, node: &Decision) {
        self.typing = false;
        if self.deal.take().is_none() {
            self.next(node);
        }
    }

    fn next(&mut self, node: &Decision) {
        // Independent draws with replacement, using the 53 bits that fit in f64.
        let bits = RandomState::new().hash_one(()) >> 11;
        let unit = bits as f64 / (1_u64 << 53) as f64;
        self.deal = sample(&node.hands, unit).map(|hand| Deal { hand, choice: None });
    }

    pub(super) fn show(&mut self, ui: &Ui, main: Rect, study: &Study, index: usize) {
        let Some(deal) = self.deal else { return };
        let node = &study.decisions[index];
        let hand = &node.hands[deal.hand];
        let graded = study.stopped == Stop::Target
            && study.gap <= f64::from(study.solved.tree().spot().target_exploitability);
        panel(ui, main);
        let compact = main.height() < 660.;
        let r = main.shrink(if compact { 18. } else { 24. });
        let y = r.top() + 14.;
        heading(ui, pos2(r.left(), y), "Session", 16., TEXT);
        label(
            ui,
            pos2(r.left() + 87., y),
            format!(
                "{} answered    ·    {} graded    ·    EV cost  {} bb",
                self.answered,
                self.graded,
                bb(self.loss)
            ),
            15.,
            MUTED,
        );
        let reset = rect(r.right() - 124., r.top() - 2., 124., 32.);
        if button(ui, reset, "Reset session", None) && !repeating(ui) {
            *self = Self::default();
            self.next(node);
            return;
        }
        ui.painter()
            .hline(r.x_range(), y + 30., Stroke::new(1., LINE));
        let controls = r.with_min_y(r.bottom() - if compact { 158. } else { 179. });
        let felt = r.with_min_y(y + 40.).with_max_y(controls.top() - 12.);
        table::show(ui, felt, study, index, hand);

        // A single-line editor surrenders focus on Return before we render.
        let was_typing = std::mem::replace(&mut self.typing, ui.ctx().text_edit_focused());
        let key = if was_typing { None } else { shortcut(ui) };
        let one = node.hands.len() == 1;
        let label_next = if one { "Retry hand" } else { "Next hand" };
        if let Some(choice) = deal.choice {
            feedback(ui, controls, node, hand, choice, graded);
            let next = rect(r.right() - 132., r.bottom() - 37., 132., 37.);
            let advance = button(ui, next, label_next, Some(MINT)) && !repeating(ui)
                || matches!(key, Some(Key::Enter | Key::Space));
            if !one
                && let Some((miss_node, miss_hand)) = self.miss
                && miss_node == index
            {
                let title = if miss_hand == deal.hand {
                    "Retry hand"
                } else {
                    "Retry miss"
                };
                if button(ui, next.translate(vec2(-142., 0.)), title, None) && !repeating(ui) {
                    self.deal = Some(Deal {
                        hand: miss_hand,
                        choice: None,
                    });
                    return;
                }
            }

            if advance {
                self.next(node);
            }
        } else if let Some(choice) = choices(ui, controls, node, key, graded) {
            self.answer(index, hand, choice, graded);
            if ui.ctx().egui_wants_keyboard_input() {
                let id = ui.make_persistent_id(label_next);
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
    }

    fn answer(&mut self, node: usize, hand: &Hand, choice: usize, graded: bool) {
        let Some(deal) = &mut self.deal else { return };
        deal.choice = Some(choice);
        self.answered += 1;
        if graded {
            let loss = hand.loss(choice);
            self.graded += 1;
            self.loss += f64::from(loss);
            if loss > CLOSE {
                self.miss = Some((node, deal.hand));
            } else if self.miss == Some((node, deal.hand)) {
                self.miss = None;
            }
        }
    }
}

fn choices(
    ui: &Ui,
    r: Rect,
    node: &Decision,
    shortcut: Option<Key>,
    graded: bool,
) -> Option<usize> {
    let start = pos2(r.left(), r.top() + 12.);
    let end = pos2(r.right(), start.y);
    let tiles = r.with_min_y(r.top() + 39.).with_max_y(r.bottom() - 51.);
    let footer = pos2(r.left(), r.bottom() - 18.);

    heading(ui, start, "What would you play?", 20., TEXT);
    right(
        ui,
        end,
        format!("Press 1–{} or click  ·  Amounts in bb", node.actions.len()),
        14.,
        MUTED,
    );
    let mut picked = None;
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4];
    for (i, a) in node.actions.iter().enumerate() {
        let (name, color) = move_label(a, i);
        let tile = tile(tiles, i, node.actions.len());
        let b = hit(ui, tile, ("practice choice", i));
        let hot = b.hovered() || b.has_focus();
        let p = ui.painter();
        let fill = if b.is_pointer_button_down_on() {
            color.gamma_multiply(0.82)
        } else if hot {
            color.lerp_to_gamma(Color32::WHITE, 0.16)
        } else {
            color
        };
        p.rect_filled(tile, 9, fill);
        if hot {
            outline(ui, tile.expand(2.), 10, TEXT);
        }
        let key = tile.left_center() + vec2(24., 0.);
        p.rect_filled(
            Rect::from_center_size(key, vec2(24., 24.)),
            5,
            Color32::from_black_alpha(34),
        );
        p.text(key, Align2::CENTER_CENTER, i + 1, bold(14.), INK);
        p.text(
            tile.center() + vec2(15., 0.),
            Align2::CENTER_CENTER,
            &name,
            fit(ui, &name, 18., tile.width() - 56.),
            INK,
        );
        if (b.clicked() && !repeating(ui)) || shortcut.is_some_and(|k| keys.get(i) == Some(&k)) {
            picked.get_or_insert(i);
        }
    }

    let (note, col) = if !graded && node.missing_ev > 0. {
        (
            "Target missed. Practice skips hands without EVs and leaves your grade unchanged.",
            GOLD,
        )
    } else if !graded {
        (
            "The solve missed its target. You can try this hand without affecting your grade.",
            GOLD,
        )
    } else if node.missing_ev > 0. {
        (
            "Only hands with action EVs are dealt. Their deal shares set the odds of each draw.",
            GOLD,
        )
    } else if node.hands.len() == 1 {
        (
            "Only one hand reaches this decision. You can play it again after your choice.",
            MUTED,
        )
    } else {
        (
            "Draws account for both players’ actions and card removal. Hands can repeat.",
            MUTED,
        )
    };

    label(ui, footer, note, 14., col);
    picked
}

fn feedback(ui: &Ui, r: Rect, node: &Decision, hand: &Hand, choice: usize, graded: bool) {
    let start = pos2(r.left(), r.top() + 12.);
    let end = pos2(r.right(), start.y);
    let tiles = r.with_min_y(r.top() + 39.).with_max_y(r.bottom() - 51.);
    let footer = pos2(r.left(), r.bottom() - 18.);

    let loss = hand.loss(choice);
    let best_ev = hand.best_ev();
    let close = loss <= CLOSE
        && hand
            .ev
            .iter()
            .enumerate()
            .any(|(i, &ev)| i != choice && best_ev - ev <= CLOSE);
    let (verdict, color) = if !graded {
        ("Provisional · not graded", GOLD)
    } else if close {
        ("Close · within 0.01 bb", MINT)
    } else if loss == 0. {
        ("Best EV", MINT)
    } else {
        ("Lower EV", GOLD)
    };
    heading(ui, start, verdict, 19., color);
    right(
        ui,
        end,
        format!("EV loss  {} bb", bb(f64::from(loss))),
        17.,
        TEXT,
    );

    for (i, a) in node.actions.iter().enumerate() {
        let (name, color) = move_label(a, i);
        let tile = tile(tiles, i, node.actions.len());
        ui.painter().rect_filled(tile, 9, WELL);
        if i == choice {
            outline(ui, tile, 9, color);
            let chosen = format!("You chose {name}");
            ui.painter().text(
                pos2(r.center().x, start.y),
                Align2::CENTER_CENTER,
                &chosen,
                fit(ui, &chosen, 15., r.width() - 450.),
                color,
            );
        }
        let at = tile.center();
        ui.painter().text(
            at - vec2(0., tile.height() * 0.21),
            Align2::CENTER_CENTER,
            &name,
            fit(ui, &name, 16., tile.width() - 12.),
            color,
        );
        let values = format!(
            "{} bb   ·   {}",
            bb(hand.ev[i].into()),
            reach(hand.frequency[i])
        );
        ui.painter().text(
            at + vec2(0., tile.height() * 0.17),
            Align2::CENTER_CENTER,
            &values,
            fit(ui, &values, 14., tile.width() - 10.),
            TEXT,
        );
    }

    let tip = if graded && loss > CLOSE {
        let best = hand.ev.iter().position(|v| *v == best_ev).unwrap();
        format!(
            "{} leads by {} bb in this solve.",
            move_label(&node.actions[best], best).0,
            bb(loss.into())
        )
    } else if !graded {
        "The target was missed. Session cost is unchanged.".into()
    } else if close {
        "The mix shows how often the solver plays each action.".into()
    } else {
        "EV loss compares your choice to the best average payoff.".into()
    };
    label(ui, footer - vec2(0., 10.), tip, 14., TEXT);
    label(
        ui,
        footer + vec2(0., 10.),
        if graded && close {
            "Tiny EV gaps can change with more solving.   /   Return or Space"
        } else {
            "Percentages show the solver’s mix.   /   Return or Space to deal"
        },
        13.,
        MUTED,
    );
}

// Keep small measured differences visible in both action EVs and the total.
fn bb(value: f64) -> String {
    if value == 0. {
        "0.000".into()
    } else if value.abs() < 0.000001 {
        format!("{value:.2e}")
    } else if value.abs() < f64::from(CLOSE) {
        format!("{value:.6}")
    } else {
        format!("{value:.3}")
    }
}

fn tile(area: Rect, i: usize, count: usize) -> Rect {
    let step = (area.width() + 10.) / count as f32;
    rect(
        area.left() + step * i as f32,
        area.top(),
        step - 10.,
        area.height(),
    )
}

fn move_label(a: &wsolver::navigation::Action, i: usize) -> (String, Color32) {
    let (name, color) = action(a, i);
    match a.kind {
        Kind::Raise => (format!("Raise to {}", chips(a.amount)), color),
        Kind::AllIn => (format!("All-in to {}", chips(a.amount)), color),
        _ => (name, color),
    }
}

// egui also delivers held Return and Space as clicks on a focused button.
fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: Key::Enter | Key::Space,
                    pressed: true,
                    repeat: true,
                    ..
                }
            )
        })
    })
}

fn shortcut(ui: &Ui) -> Option<Key> {
    if ui.memory(|m| !m.allows_interaction(ui.layer_id()))
        || ui.ctx().text_edit_focused()
        || Popup::is_any_open(ui.ctx())
    {
        return None;
    }
    let focused = ui.ctx().egui_wants_keyboard_input();
    ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if i.focused
                && modifiers.is_none()
                && !(focused && matches!(key, Key::Enter | Key::Space)) =>
            {
                Some(*key)
            }
            _ => None,
        })
    })
}

#[test]
fn only_live_hands_occupy_their_share_of_the_draw() {
    let hands = [0., f64::NAN, f64::INFINITY, -1., 0.125, 0.375].map(|deal_share| Hand {
        weight: 1.,
        deal_share,
        cards: [0, 1],
        frequency: vec![],
        ev: vec![],
    });
    assert_eq!(sample(&hands[..4], 0.), None);
    assert_eq!(sample(&hands[..5], 0.999), Some(4));
    assert_eq!(
        [0., 0.249, 0.25, 0.999].map(|x| sample(&hands, x)),
        [Some(4), Some(4), Some(5), Some(5)]
    );
}

#[test]
fn shared_ace_changes_the_odds_of_drawing_aces() {
    let study = crate::desktop::model::Setup {
        board: "Qs 9h 4d 2c 6s".into(),
        oop: "AsAd,KhKc:0.5".into(),
        ip: "AsAh,TsTd:0.5".into(),
        ..Default::default()
    }
    .solve()
    .unwrap();
    let root = &study.decisions[0];
    // AA can face only TT (0.5). KK can face AA (0.5) or TT (0.25).
    let aces = root.cells[0].indices[0];
    assert_eq!(root.hands[aces].deal_share, 0.5 / 1.25);
    let draws = (0..1000)
        .filter(|i| sample(&root.hands, (f64::from(*i) + 0.5) / 1000.) == Some(aces))
        .count();
    assert_eq!(draws, 400);
}
