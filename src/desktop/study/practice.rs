mod drill;
mod history;
mod play;
mod range;
mod table;

use history::{Grade, History, Journal};

use super::*;
use std::hash::{BuildHasher, RandomState};
use wsolver::{Stop, navigation::Kind};

// Coaching tolerance only. Totals include the full loss of every graded answer.
const CLOSE: f32 = 0.01;

#[derive(Default)]
pub(super) struct Practice {
    deal: Option<Deal>,
    play: Option<play::Table>,
    range: Option<range::Exercise>,
    drill: Option<drill::Drill>,
    dialog: Option<drill::Dialog>,
    typing: bool,
    history: History,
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
    retry: bool,
}

impl Deal {
    fn new(hand: usize) -> Self {
        Self {
            hand,
            choice: None,
            retry: false,
        }
    }
}

fn random_unit() -> f64 {
    // Independent draws with replacement, using the 53 bits that fit in f64.
    let bits = RandomState::new().hash_one(()) >> 11;
    bits as f64 / (1_u64 << 53) as f64
}

fn weighted<T>(items: impl Iterator<Item = (T, f64)> + Clone, fraction: f64) -> Option<T> {
    let live = items.filter(|(_, weight)| weight.is_finite() && *weight > 0.);
    let total: f64 = live.clone().map(|(_, weight)| weight).sum();
    let point = fraction * total;
    let mut cumulative = 0.;
    let mut last = None;
    for (item, weight) in live {
        cumulative += weight;
        if point < cumulative {
            return Some(item);
        }
        last = Some(item);
    }
    last // Multiplication can round up to the end of the final interval.
}

fn on_target(study: &Study) -> bool {
    study.stopped == Stop::Target
        && study.gap <= f64::from(study.solved.tree().spot().target_exploitability)
}

fn sample(hands: &[Hand], fraction: f64) -> Option<usize> {
    weighted(
        hands.iter().enumerate().map(|(i, h)| (i, h.deal_share)),
        fraction,
    )
}

impl Practice {
    pub(super) fn active(&self) -> bool {
        self.deal.is_some()
    }

    pub(super) fn toggle(&mut self, node: &Decision) {
        self.range = None;
        self.typing = false;
        self.drill = None;
        self.dialog = None;
        if self.deal.take().is_none() {
            self.next(node);
        }
    }

    fn next(&mut self, node: &Decision) {
        self.deal = sample(&node.hands, random_unit()).map(Deal::new);
    }

    pub(super) fn show(&mut self, ui: &Ui, main: Rect, study: &Study, index: usize) {
        if let Some(exercise) = &mut self.range {
            if exercise.show(ui, study, index) {
                self.range = None;
                ui.ctx().request_discard("Return to the same practice hand");
            }
            return;
        }
        if let Some(table) = &mut self.play {
            if table.show(ui, study, index) {
                self.play = None;
                ui.ctx().request_discard("Return to practice");
            }
            return;
        }
        // Keep the journal in this window, independent of solved Study sessions.
        let id = Id::unique("practice journal");
        let mut journal = ui
            .data_mut(|data| data.remove_temp::<Journal>(id))
            .unwrap_or_else(Journal::load);
        self.draw(ui, main, study, index, &mut journal);
        ui.data_mut(|data| data.insert_temp(id, journal));
    }

    fn draw(&mut self, ui: &Ui, main: Rect, study: &Study, current: usize, journal: &mut Journal) {
        let index = self.drill.as_ref().map_or(current, |set| set.node);
        let Some(deal) = self.deal else { return };
        let node = &study.decisions[index];
        let hand = &node.hands[deal.hand];
        let graded = on_target(study);
        panel(ui, main);
        let compact = main.height() < 660.;
        let r = main.shrink(if compact { 18. } else { 24. });
        let y = r.top() + 14.;
        let controls = r.with_min_y(r.bottom() - if compact { 158. } else { 179. });
        let felt = r.with_min_y(y + 40.).with_max_y(controls.top() - 12.);
        table::show(ui, felt, study, index, hand);

        if self.dialog.is_some() {
            self.show_dialog(ui, study, current);
            return;
        }
        let reset = rect(r.right() - 116., r.top() - 2., 116., 32.);
        let history = rect(reset.left() - 88., reset.top(), 80., 32.);
        let control = rect(history.left() - 78., reset.top(), 70., 32.);
        if let Some(set) = &self.drill {
            set.progress(ui, pos2(r.left(), y));
            if button(ui, control, "End drill", None) && !repeating(ui) {
                self.drill = None;
                self.next(&study.decisions[current]);
                return;
            }
        } else {
            let play = rect(control.left() - 108., reset.top(), 100., 32.);
            let range = rect(play.left() - 138., reset.top(), 130., 32.);
            let narrow = range.left() - r.left() < 390.;
            let mut summary = format!("{} answered   ·   {} graded", self.answered, self.graded);
            if self.graded > 0 && (!deal.retry || deal.choice.is_some()) {
                summary.push_str(if narrow { "\n" } else { "   ·   " });
                summary.push_str(&format!("EV cost  {} bb", bb(self.loss)));
            }
            let mut x = r.left();
            if !compact && !narrow {
                heading(ui, pos2(x, y), "Session", 16., TEXT);
                x += 74.;
            }
            ui.painter().text(
                pos2(x, y),
                Align2::LEFT_CENTER,
                &summary,
                fit(ui, &summary, 14., range.left() - x - 8.),
                MUTED,
            );
            if button(ui, range, "Range exercise", None) && !repeating(ui) {
                self.range = Some(range::Exercise::new(node));
                ui.ctx().request_discard("Practice this range");
                return;
            }
            if button(ui, play, "Play hand", Some(MINT)) && !repeating(ui) {
                self.play = Some(play::Table::new(study, current));
                ui.ctx().request_discard("Deal a new practice hand");
                return;
            }
            if button(ui, control, "Drill", None) && !repeating(ui) {
                self.dialog = Some(drill::Dialog::open());
                return;
            }
        }
        if button(ui, history, "History", journal.error.map(|_| CORAL)) && !repeating(ui) {
            self.history.open();
        }
        if button(ui, reset, "Reset session", None) && !repeating(ui) {
            *self = Self {
                history: std::mem::take(&mut self.history),
                ..Self::default()
            };
            self.next(&study.decisions[current]);
            return;
        }
        ui.painter()
            .hline(r.x_range(), y + 30., Stroke::new(1., LINE));
        if self.history.open {
            if let Some(hand) = self.history.show(ui, journal, node, index) {
                self.retry(hand);
            }
            return;
        }
        // A single-line editor surrenders focus on Return before we render.
        let was_typing = std::mem::replace(&mut self.typing, ui.ctx().text_edit_focused());
        let key = if was_typing { None } else { shortcut(ui) };
        let one = node.hands.len() == 1;
        let label_next = match &self.drill {
            Some(set) => set.next_label(),
            None if one => "Retry hand",
            None => "Next hand",
        };
        if let Some(choice) = deal.choice {
            feedback(ui, controls, study, node, hand, choice);
            let next = rect(r.right() - 132., r.bottom() - 37., 132., 37.);
            let advance = button(ui, next, label_next, Some(MINT)) && !repeating(ui)
                || matches!(key, Some(Key::Enter | Key::Space));
            let retry = if self.drill.is_some() {
                (!deal.retry).then_some(deal.hand)
            } else {
                self.miss
                    .filter(|&(line, _)| !one && line == index)
                    .map(|(_, hand)| hand)
            };
            if let Some(hand) = retry {
                let title = if hand == deal.hand {
                    "Retry hand"
                } else {
                    "Retry miss"
                };
                if button(ui, next.translate(vec2(-142., 0.)), title, None) && !repeating(ui) {
                    self.retry(hand);
                    return;
                }
            }

            if advance {
                self.advance(study, current);
            }
        } else if let Some(choice) = choices(ui, controls, node, key, graded) {
            let grade = Grade::new(hand, choice, graded);
            self.history
                .record(journal, study, index, hand, choice, grade);
            self.answer(index, choice, grade);
            if ui.ctx().egui_wants_keyboard_input() {
                let id = ui.make_persistent_id(label_next);
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
    }

    fn answer(&mut self, node: usize, choice: usize, grade: Grade) {
        let Some(deal) = &mut self.deal else { return };
        deal.choice = Some(choice);
        self.answered += 1;
        if let Some(set) = &mut self.drill
            && !deal.retry
        {
            set.grades.push(grade);
        }
        if let Some(loss) = grade.loss() {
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
    let picked = action_buttons(ui, tiles, node.actions.iter().copied(), shortcut);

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

fn action_buttons(
    ui: &Ui,
    tiles: Rect,
    actions: impl ExactSizeIterator<Item = wsolver::navigation::Action>,
    shortcut: Option<Key>,
) -> Option<usize> {
    let count = actions.len();
    let mut picked = None;
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    for (i, a) in actions.enumerate() {
        let (name, color) = move_label(&a, i);
        let tile = tile(tiles, i, count);
        let b = hit(ui, tile, ("practice choice", i));
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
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
        let stacked = if count > 3 {
            name.rsplit_once(' ')
        } else {
            None
        };
        let key = tile.left_center()
            + if stacked.is_some() {
                vec2(20., -14.)
            } else {
                vec2(24., 0.)
            };
        p.rect_filled(
            Rect::from_center_size(key, vec2(24., 24.)),
            5,
            Color32::from_black_alpha(34),
        );
        p.text(key, Align2::CENTER_CENTER, i + 1, bold(14.), INK);
        let title = if let Some((title, amount)) = stacked {
            p.text(
                tile.center() + vec2(0., 14.),
                Align2::CENTER_CENTER,
                amount,
                fit(ui, amount, 18., tile.width() - 8.),
                INK,
            );
            title
        } else {
            &name
        };
        p.text(
            pos2(tile.center().x + 15., key.y),
            Align2::CENTER_CENTER,
            title,
            fit(ui, title, 18., tile.width() - 48.),
            INK,
        );
        if (b.clicked() && !repeating(ui)) || shortcut.is_some_and(|k| keys.get(i) == Some(&k)) {
            picked.get_or_insert(i);
        }
    }

    picked
}

fn feedback(ui: &Ui, r: Rect, study: &Study, node: &Decision, hand: &Hand, choice: usize) {
    let graded = on_target(study);
    let start = pos2(r.left(), r.top() + 12.);
    let end = pos2(r.right(), start.y);
    let tiles = r.with_min_y(r.top() + 30.).with_max_y(r.bottom() - 66.);
    let footer = pos2(r.left(), r.bottom() - 18.);

    let loss = hand.loss(choice);
    let best_ev = hand.best_ev();
    let grade = Grade::new(hand, choice, graded);
    let (verdict, color) = match grade {
        Grade::Missed => ("Provisional · not graded", GOLD),
        Grade::Close(_) => ("Close · within 0.01 bb", MINT),
        Grade::Best => ("Best EV", MINT),
        Grade::Lower(_) => ("Lower EV", GOLD),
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
        let dense = node.actions.len() > 3;
        ui.painter().text(
            at - vec2(0., tile.height() * if dense { 0.29 } else { 0.21 }),
            Align2::CENTER_CENTER,
            &name,
            fit(ui, &name, 16., tile.width() - 12.),
            color,
        );
        let ev = bb(hand.ev[i].into());
        let mix = hand_mix(hand.frequency[i]);
        let values = if dense {
            format!("{ev} bb\n{mix}")
        } else {
            format!("{ev} bb   ·   {mix}")
        };
        ui.painter().text(
            at + vec2(0., tile.height() * if dense { 0.13 } else { 0.17 }),
            Align2::CENTER_CENTER,
            &values,
            fit(ui, &values, 14., tile.width() - 10.),
            TEXT,
        );
    }

    label(
        ui,
        footer - vec2(0., 32.),
        line_reach(node.line_probability),
        14.,
        TEXT,
    );
    right(
        ui,
        pos2(r.right(), footer.y - 32.),
        "Return or Space",
        13.,
        MUTED,
    );
    let tip = if !graded {
        "The target was missed. Session cost is unchanged.".into()
    } else if let Some(note) = mix_note(
        node.actions
            .iter()
            .enumerate()
            .map(|(i, a)| (*a, hand.frequency[i], hand.ev[i])),
    ) {
        note
    } else if loss > CLOSE {
        let best = hand.ev.iter().position(|v| *v == best_ev).unwrap();
        format!(
            "{} leads by {} bb. The mix is for this hand.",
            move_label(&node.actions[best], best).0,
            bb(loss.into())
        )
    } else if matches!(grade, Grade::Close(_)) {
        "Small EV differences can change with more solving.".into()
    } else {
        "Move percentages show how this hand plays here.".into()
    };
    ui.painter().text(
        footer - vec2(0., 10.),
        Align2::LEFT_CENTER,
        &tip,
        fit(ui, &tip, 14., r.width() - 286.),
        TEXT,
    );
    label(
        ui,
        footer + vec2(0., 10.),
        gap_note(!study.solved.tree().spot().locks.is_empty()),
        13.,
        MUTED,
    );
}

fn mix_note(
    choices: impl Iterator<Item = (wsolver::navigation::Action, f32, f32)> + Clone,
) -> Option<String> {
    let (top, frequency, ev) = choices
        .clone()
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))?;
    let (best, _, best_ev) = choices.max_by(|a, b| a.2.total_cmp(&b.2))?;
    (ev < best_ev).then(|| {
        format!(
            "{} ({} of this hand’s mix) trails {} by {} bb.",
            move_label(&top, 0).0,
            hand_mix(frequency),
            move_label(&best, 0).0,
            bb((best_ev - ev).into())
        )
    })
}

fn hand_mix(frequency: f32) -> String {
    if frequency > 0.999 && frequency < 1. {
        ">99.9%".into()
    } else {
        reach(frequency)
    }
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
    move_with(a, i, display_chips)
}

fn move_with(
    a: &wsolver::navigation::Action,
    i: usize,
    amount: fn(f32) -> String,
) -> (String, Color32) {
    let (name, color) = action_with(a, i, amount);
    match a.kind {
        Kind::Raise => (format!("Raise to {}", amount(a.amount)), color),
        Kind::AllIn => (format!("All-in to {}", amount(a.amount)), color),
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
