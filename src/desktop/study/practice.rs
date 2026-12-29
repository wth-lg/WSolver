mod betting;
mod drill;
mod forecast;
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
    pause: bool,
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

impl Session {
    pub(in crate::desktop) fn saved_position(&self) -> Option<(usize, usize)> {
        self.practice.drill.as_ref().map(drill::Drill::position)
    }

    pub(in crate::desktop) fn blind_drill(&self) -> bool {
        self.practice.drill.is_some()
            && self
                .practice
                .deal
                .as_ref()
                .is_some_and(|d| d.answer.is_none())
    }

    pub(in crate::desktop) fn show_saved(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        title: Option<&str>,
    ) -> bool {
        self.practice
            .show_inner(ui, area, &self.study, self.node, title);
        std::mem::take(&mut self.practice.pause)
    }
}

enum AnswerView {
    Summary,
    Review,
    Return,
}

struct Deal {
    // Repeated cards are still a new question. Never reuse a previous deal's click targets.
    id: u64,
    hand: usize,
    answer: Option<(history::Answer, AnswerView)>,
    retry: bool,
    forecast: Option<Box<forecast::Exercise>>,
}

impl Deal {
    fn new(hand: usize) -> Self {
        Self {
            id: RandomState::new().hash_one(()),
            hand,
            answer: None,
            retry: false,
            forecast: None,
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

pub(super) fn on_target(study: &Study) -> bool {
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

    pub(super) fn focus_question(&self, ui: &Ui) {
        if let Some(deal) = &self.deal
            && deal.answer.is_none()
        {
            let id = ui.make_persistent_id(choice_key(Some(deal.id), 0));
            ui.memory_mut(|m| m.request_focus(id));
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, main: Rect, study: &Study, index: usize) {
        self.show_inner(ui, main, study, index, None);
    }

    fn show_inner(
        &mut self,
        ui: &mut Ui,
        main: Rect,
        study: &Study,
        index: usize,
        title: Option<&str>,
    ) {
        if self.history.replay(ui) || self.show_forecast(ui, main, study, index) {
            return;
        }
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
        self.draw(ui, main, study, index, &mut journal, title);
        ui.data_mut(|data| data.insert_temp(id, journal));
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        main: Rect,
        study: &Study,
        current: usize,
        journal: &mut Journal,
        title: Option<&str>,
    ) {
        let index = self.drill.as_ref().map_or(current, |set| set.node);
        let Some(deal) = &mut self.deal else { return };
        let node = &study.decisions[index];
        let hand = &node.hands[deal.hand];
        let graded = on_target(study);
        panel(ui, main);
        let compact = main.height() < 660.;
        // Keep the session bar and answer rows aligned with the table on wide displays.
        let inner = main.shrink(if compact { 18. } else { 24. });
        let r = Rect::from_center_size(inner.center(), inner.size().min(vec2(1080., 828.)));
        let y = r.top() + 14.;
        let height = match (compact, node.actions.len()) {
            (false, _) => 222.,
            (true, 4..) => 212.,
            _ => 200.,
        };
        let controls = r.with_min_y(r.bottom() - height);
        let felt = r.with_min_y(y + 40.).with_max_y(controls.top() - 12.);
        let rules = betting::rules(study, index);
        table::show(ui, felt, study, index, hand, &rules);
        let situation = || {
            let mut line = super::table::situation(&study.board, node, &hand.cards);
            if !rules.is_empty() {
                line.push_str(&format!(" {rules}."));
            }
            line
        };

        if self.dialog.is_some() {
            self.show_dialog(ui, study, current);
            return;
        }
        let reset = rect(r.right() - 116., r.top() - 2., 116., 32.);
        let history = rect(reset.left() - 88., reset.top(), 80., 32.);
        let control = rect(history.left() - 78., reset.top(), 70., 32.);
        let returning = self
            .drill
            .as_ref()
            .is_some_and(drill::Drill::is_result_retry);
        if let Some(set) = &self.drill {
            let mut start = r.left();
            if let Some(title) = title {
                if ui.max_rect().width() < 1150. {
                    let room = control.left() - start - 356.;
                    let area = rect(start, reset.top(), room, 32.);
                    let text = format!("Saved drill  ·  {title}");
                    crate::desktop::saved::row_label(
                        ui,
                        area,
                        RichText::new(text).font(bold(16.)).color(MINT),
                    );
                    start += room + 16.;
                }
                let (number, size) = set.position();
                readout(
                    ui,
                    rect(start, r.top(), 150., 32.),
                    "saved progress",
                    || format!("Question {number} of {size}"),
                );
            }
            set.progress(ui, pos2(start, y));
            if returning {
                if deal.answer.is_none()
                    && (control_button(
                        ui,
                        rect(r.right() - 154., reset.top(), 154., 32.),
                        "Back to results",
                        None,
                        deal.id,
                    ) || shortcut(ui) == Some(Key::Escape))
                {
                    self.advance(study, current);
                    ui.ctx().request_discard("Cancel the retry");
                    return;
                }
            } else if button(ui, control, "End drill", None) && !repeating(ui) {
                self.drill = None;
                if title.is_some() {
                    self.pause = true;
                    return;
                }
                self.next(&study.decisions[current]);
                return;
            }
        } else {
            let play = rect(control.left() - 108., reset.top(), 100., 32.);
            let range = rect(play.left() - 138., reset.top(), 130., 32.);
            let narrow = range.left() - r.left() < 390.;
            let mut summary = format!("{} answered   ·   {} graded", self.answered, self.graded);
            if self.graded > 0 && (!deal.retry || deal.answer.is_some()) {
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
            if button(ui, play, "Play hand", None) && !repeating(ui) {
                self.play = Some(play::Table::new(study, current));
                ui.ctx().request_discard("Deal a new practice hand");
                return;
            }
            if button(ui, control, "Drill", None) && !repeating(ui) {
                self.dialog = Some(drill::Dialog::open());
                return;
            }
        }
        if !returning
            && button(ui, history, "History", journal.error.map(|_| CORAL))
            && !repeating(ui)
        {
            self.history.open();
        }
        if !returning && button(ui, reset, "Reset session", None) && !repeating(ui) {
            *self = Self {
                history: std::mem::take(&mut self.history),
                ..Self::default()
            };
            self.next(&study.decisions[current]);
            ui.ctx().request_discard("Reset practice");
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
        if let Some((answer, view)) = &mut deal.answer {
            match view {
                AnswerView::Review => {
                    ui.ctx()
                        .accesskit_node_builder(ui.unique_id(), |n| n.set_hidden());
                    let pause =
                        (title.is_some() && self.drill.is_some()).then_some(&mut self.pause);
                    if answer.review(ui, "Back to answer", pause) {
                        *view = AnswerView::Return;
                    }
                    return;
                }
                // egui clears focus on each Escape repeat, even after the modal closes.
                AnswerView::Return
                    if !ui.input(|i| i.key_down(Key::Escape))
                        && ui.memory(|m| m.allows_interaction(ui.layer_id())) =>
                {
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id((deal.id, REVIEW))));
                    *view = AnswerView::Summary;
                }
                _ => {}
            }
            readout(ui, felt, "answered hand", situation);
            answer.feedback(ui, controls);
            let next = rect(r.right() - 132., r.bottom() - 37., 132., 37.);
            let retry = if self.drill.is_some() {
                (!deal.retry).then_some(deal.hand)
            } else {
                self.miss
                    .filter(|&(line, _)| !one && line == index)
                    .map(|(_, hand)| hand)
            };
            let retry_button = next.translate(vec2(-142., 0.));
            let first = if retry.is_some() { retry_button } else { next };
            let review = rect(first.left() - 180., next.top(), 170., next.height());
            if control_button(ui, review, REVIEW, None, deal.id) || key == Some(Key::R) {
                *view = AnswerView::Review;
                ui.ctx().request_discard("Review this answer");
                return;
            }
            if let Some(hand) = retry {
                let title = if hand == deal.hand {
                    "Retry hand"
                } else {
                    "Retry miss"
                };
                if control_button(ui, retry_button, title, None, deal.id) {
                    self.retry(hand);
                    self.focus_question(ui);
                    ui.ctx().request_discard("Retry practice hand");
                    return;
                }
            }

            if control_button(ui, next, label_next, Some(MINT), deal.id)
                || matches!(key, Some(Key::Enter | Key::Space))
            {
                self.advance(study, current);
                self.focus_question(ui);
                ui.ctx().request_discard("Next practice hand");
            }
        } else {
            announce(ui, felt, ("question", deal.id), || {
                let mut question = situation();
                if returning {
                    question.push_str(" Retry. Your original drill score stays the same.");
                }
                question.push_str(" What would you play?");
                for (i, action) in node.actions.iter().enumerate() {
                    let name = move_label(action, i).0;
                    question.push_str(&format!(" {} for {name}.", i + 1));
                }
                question
            });
            if title.is_some() && ui.max_rect().width() < 1150. {
                right(
                    ui,
                    controls.right_bottom() - vec2(0., 18.),
                    "Switch tabs and resume from Home in this window.",
                    14.,
                    MINT,
                );
            }
            let choice = choices(ui, controls, node, key, graded, deal.id, compact);
            if self.drill.is_none()
                && title.is_none()
                && control_button(
                    ui,
                    rect(controls.left() + 235., controls.top() - 4., 132., 32.),
                    "Forecast mix",
                    None,
                    deal.id,
                )
            {
                deal.forecast = Some(Box::new(forecast::Exercise::new(node)));
                ui.ctx().request_discard("Forecast this hand");
                return;
            }
            let Some(choice) = choice else { return };
            let grade = Grade::new(hand, choice, graded);
            let answer = self
                .history
                .record(journal, study, index, hand, choice, grade);
            deal.answer = Some((answer, AnswerView::Summary));
            let id = ui.make_persistent_id((deal.id, label_next));
            self.answer(index, choice, grade);
            ui.ctx().request_discard("Show practice answer");
            if key.is_some() || ui.ctx().egui_wants_keyboard_input() {
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
    }

    fn answer(&mut self, node: usize, choice: usize, grade: Grade) {
        let Some(deal) = &mut self.deal else { return };
        self.answered += 1;
        if let Some(set) = &mut self.drill
            && !deal.retry
        {
            set.record(node, deal.hand, choice, grade);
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

fn announce(ui: &Ui, r: Rect, key: impl AsIdSalt + Copy, text: impl Fn() -> String) {
    readout(ui, r, key, text);
    let id = ui.make_persistent_id(key);
    if ui.ctx().has_accesskit_node(id) {
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_live(accesskit::Live::Polite));
    }
}

fn choices(
    ui: &Ui,
    r: Rect,
    node: &Decision,
    shortcut: Option<Key>,
    graded: bool,
    deal: u64,
    compact: bool,
) -> Option<usize> {
    let start = pos2(r.left(), r.top() + 12.);
    let end = pos2(r.right(), start.y);
    let slot = r.with_min_y(r.top() + 39.).with_max_y(r.bottom() - 51.);
    let height = if compact { 64. } else { 72. };
    let tiles = Rect::from_center_size(slot.center(), vec2(slot.width(), height));
    let footer = pos2(r.left(), r.bottom() - 18.);

    heading(ui, start, "What would you play?", 20., TEXT);
    right(
        ui,
        end,
        if node.actions.len() == 1 {
            "Press 1 or click  ·  Amounts in bb".into()
        } else {
            format!("Press 1–{} or click  ·  Amounts in bb", node.actions.len())
        },
        14.,
        MUTED,
    );
    let picked = action_tiles(
        ui,
        tiles,
        node.actions.iter().copied(),
        shortcut,
        Some(deal),
    );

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
    action_tiles(ui, tiles, actions, shortcut, None)
}

fn choice_key(deal: Option<u64>, index: usize) -> impl std::hash::Hash + std::fmt::Debug {
    ("practice choice", deal, index)
}

fn action_tiles(
    ui: &Ui,
    tiles: Rect,
    actions: impl ExactSizeIterator<Item = wsolver::navigation::Action>,
    shortcut: Option<Key>,
    deal: Option<u64>,
) -> Option<usize> {
    let count = actions.len();
    let mut picked = None;
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    for (i, a) in actions.enumerate() {
        let (name, color) = move_label(&a, i);
        let tile = tile(tiles, i, count);
        let b = hit(ui, tile, choice_key(deal, i));
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
        let hot = b.hovered() || b.has_focus();
        let p = ui.painter();
        p.rect_filled(
            tile,
            9,
            if b.is_pointer_button_down_on() {
                WELL
            } else {
                rgb(34, 44, 60)
            },
        );
        outline(ui, tile, 9, LINE);
        p.rect_filled(
            rect(tile.left() + 1., tile.top() + 10., 4., tile.height() - 20.),
            2,
            color,
        );
        if hot {
            outline(ui, tile.expand(2.), 10, TEXT);
        }
        let key = tile.left_center() + vec2(24., 0.);
        p.rect_filled(Rect::from_center_size(key, vec2(24., 24.)), 5, WELL);
        p.text(key, Align2::CENTER_CENTER, i + 1, bold(14.), TEXT);
        let center = tile.center() + vec2(15., 0.);
        let width = tile.width() - 52.;
        let font = fit(ui, &name, 18., width);
        if font.size < 16.
            && let Some((title, amount)) = name.rsplit_once(' ')
        {
            for (line, dy) in [(title, -12.), (amount, 12.)] {
                p.text(
                    center + vec2(0., dy),
                    Align2::CENTER_CENTER,
                    line,
                    fit(ui, line, 18., width),
                    TEXT,
                );
            }
        } else {
            p.text(center, Align2::CENTER_CENTER, &name, font, TEXT);
        }
        if (b.clicked() && !repeating(ui)) || shortcut.is_some_and(|k| keys.get(i) == Some(&k)) {
            picked.get_or_insert(i);
        }
    }

    picked
}

const REVIEW: &str = "Review this answer";

fn control_button(ui: &Ui, r: Rect, text: &str, accent: Option<Color32>, deal: u64) -> bool {
    let response = keyed_button(ui, r, text, accent, (deal, text));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let clicked = response.clicked();
    if text == REVIEW {
        response.on_hover_text("Press R to review this hand. Escape returns to your answer.");
    }
    clicked && !repeating(ui)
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
            reach(frequency),
            move_label(&best, 0).0,
            bb((best_ev - ev).into())
        )
    })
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
pub(super) fn repeating(ui: &Ui) -> bool {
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
