use super::{action_name, bb, decision, history, solve::Book};
use crate::desktop::{model::class, paint::*};
use chop_solver::{
    cards::Card,
    equity::{COMBOS, combo_cards},
};
use eframe::egui::*;
use std::hash::{BuildHasher, RandomState};
use wsolver::table::{
    Action, Node,
    heads_up::{Chart, class_index},
};

mod feedback;

pub(super) struct Drill {
    hand: usize,
    cards: [Card; 2],
    answer: Option<usize>,
    changed: u64,
    last_frame: u64,
}

fn unit() -> f64 {
    (RandomState::new().hash_one(()) >> 11) as f64 / (1_u64 << 53) as f64
}

// Shares already include both players' actions, blockers and class multiplicity.
fn sample(chart: &Chart, unit: f64) -> Option<usize> {
    let live = chart.classes.iter().enumerate().filter_map(|(i, row)| {
        let share = row.as_ref()?.share;
        (share > 0.).then_some((i, share))
    });
    let point = unit * live.clone().map(|(_, share)| share).sum::<f64>();
    let mut end = 0.;
    let mut last = None;
    for (i, share) in live {
        end += share;
        if point < end {
            return Some(i);
        }
        last = Some(i);
    }
    last
}

pub(super) fn shortcut(ui: &Ui, key: Key) -> bool {
    ui.is_enabled()
        && !ui.ctx().text_edit_focused()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|i| {
            i.focused
                && i.events.iter().any(|event| {
                    matches!(event, Event::Key {
                        key: k, pressed: true, repeat: false, modifiers, ..
                    } if *k == key && modifiers.is_none())
                })
                && i.consume_key(Modifiers::NONE, key)
        })
}

// egui can activate the newly focused button while Return or Space is held.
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

pub(super) fn start(ui: &Ui, area: Rect, chart: &Chart) -> Option<Drill> {
    chart.mix.as_ref()?;
    let r = rect(area.left() + 291., area.top() + 1., 184., 36.);
    let b = button_response(ui, r, "Practice this decision", Some(MINT));
    b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), "Practice this decision"));
    let hint = "Press P to draw a new hand from the range at this decision.";
    ui.ctx()
        .accesskit_node_builder(b.id, |n| n.set_description(hint));
    label(ui, r.right_center() + vec2(10., 0.), "P", 14., MUTED);
    if !repeating(ui) && (b.clicked() || shortcut(ui, Key::P)) {
        return Drill::draw(chart, ui.ctx().cumulative_frame_nr());
    }
    b.on_hover_text(hint);
    None
}

impl Drill {
    fn draw(chart: &Chart, frame: u64) -> Option<Self> {
        let hand = sample(chart, unit())?;
        // All suit variants have the same price in this game.
        let mut members = (0..COMBOS).filter(|&i| class_index(i) == Some(hand));
        let offset = (unit() * members.clone().count() as f64) as usize;
        let cards = combo_cards(members.nth(offset)?);
        Some(Self {
            hand,
            cards,
            answer: None,
            changed: frame,
            last_frame: frame,
        })
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        book: &Book,
        chart: &Chart,
        cap: u32,
        line: &[(Action, usize)],
    ) -> bool {
        let frame = ui.ctx().cumulative_frame_nr();
        // A different workspace page took over. Never resume its old question.
        if frame > self.last_frame + 1 || shortcut(ui, Key::Escape) {
            return false;
        }
        self.last_frame = frame;
        let ready = frame != self.changed && !repeating(ui);
        let back = rect(area.right() - 148., area.top() + 1., 148., 36.);
        right(ui, back.left_center() - vec2(12., 0.), "Esc", 14., MUTED);
        if button(ui, back, "Back to chart", None) && ready {
            return false;
        }
        let model = format!("Stock  ·  {} fixed rounds  ·  No rake", book.iterations);
        let info = rect(area.left() + 291., area.top(), 400., 38.);
        label(ui, info.left_center(), &model, 15., MUTED);
        readout(ui, info, "practice model", || model.clone());
        let body = area.with_min_y(area.top() + 52.);
        let left = body.with_max_x(body.left() + body.width() * 0.44);
        let detail = body.with_min_x(left.right() + 14.);
        panel(ui, left);
        panel(ui, detail);
        let node = book.tree.node(chart.node).unwrap();
        let path = if line.is_empty() {
            "Blinds posted  ·  First to act".into()
        } else {
            history(book, line, cap).replace("   /   ", " / ")
        };
        self.context(ui, left.shrink(22.), node, chart.actor, cap, &path);
        let r = detail.shrink(22.);
        let ui = &ui.new_child(
            UiBuilder::new()
                .id_salt(("chart drill", self.changed))
                .max_rect(r),
        );
        if let Some(pick) = self.answer {
            feedback::show(ui, r, chart, cap, self.hand, pick);
            right(ui, r.right_bottom() - vec2(162., 21.), "N", 15., MUTED);
            let next = button_response(
                ui,
                rect(r.right() - 150., r.bottom() - 42., 150., 42.),
                "Next hand",
                Some(MINT),
            );
            next.widget_info(|| WidgetInfo::labeled(Role::Button, next.enabled(), "Next hand"));
            ui.ctx().accesskit_node_builder(next.id, |n| {
                n.set_description("Press N to draw again at this decision.")
            });
            if frame == self.changed {
                next.request_focus();
            }
            if ready && (next.clicked() || shortcut(ui, Key::N)) {
                *self = Self::draw(chart, frame).expect("same reached decision");
                ui.ctx().request_discard("Draw another preflop hand");
            }
        } else if let Some(pick) = question(ui, r, node, chart.actor, cap, frame == self.changed)
            && ready
        {
            self.answer = Some(pick);
            self.changed = frame;
            ui.ctx().request_discard("Compare preflop moves");
        }
        true
    }

    fn context(&self, ui: &Ui, r: Rect, node: Node<'_>, actor: usize, cap: u32, path: &str) {
        let at = |x, y| r.min + vec2(x, y);
        let title = if actor == 0 {
            "Button  ·  Small blind"
        } else {
            "Big blind"
        };
        let start = format!("{} bb each at the start", bb(cap));
        let blinds = "Button (BTN) 0.5 bb   /   Big blind (BB) 1 bb";
        heading(ui, at(0., 15.), title, 22., TEXT);
        label(ui, at(0., 49.), &start, 16., TEXT);
        label(ui, at(0., 74.), blinds, 15., MUTED);
        for (i, c) in self.cards.iter().enumerate() {
            card(
                ui,
                rect(r.left() + i as f32 * 90., r.top() + 107., 80., 106.),
                *c,
            );
        }
        let hand = class(self.hand);
        let kind = if hand.ends_with('s') {
            "Suited"
        } else if hand.ends_with('o') {
            "Offsuit"
        } else {
            "Pocket pair"
        };
        heading(ui, at(200., 145.), &hand, 34., TEXT);
        label(ui, at(200., 181.), kind, 16., MUTED);
        let bets = node.bets();
        let amounts = [
            ("Pot", bets.iter().sum()),
            ("To call", bets[1 - actor] - bets[actor]),
            ("Behind", cap - bets[actor]),
        ];
        for (i, (name, n)) in amounts.iter().enumerate() {
            let x = r.width() * i as f32 / 3.;
            label(ui, at(x, 252.), name, 15., MUTED);
            heading(ui, at(x, 283.), format!("{} bb", bb(*n)), 21., TEXT);
        }
        label(ui, at(0., 331.), "Action so far", 15., MUTED);
        label(ui, at(0., 361.), path, 16., TEXT);
        let note = "Hands are drawn by how often they reach this spot.";
        label(ui, r.left_bottom() - vec2(0., 10.), note, 14., MUTED);
        readout(ui, r, "preflop hand", || {
            format!(
                "You are the {title}. {start}. {blinds}. {hand}, {kind}. {}. {}. {path}. {note}",
                card_names(&self.cards),
                decision::pressure(node, actor, cap)
            )
        });
    }
}

fn question(
    ui: &Ui,
    r: Rect,
    node: Node<'_>,
    actor: usize,
    cap: u32,
    focus: bool,
) -> Option<usize> {
    let count = node.choices().len();
    let guide = format!("Click a move or press 1–{count}. Pay is the extra cost now.");
    heading(ui, r.min + vec2(0., 15.), "Your move", 24., TEXT);
    label(ui, r.min + vec2(0., 54.), &guide, 16., MUTED);
    readout(ui, r.with_max_y(r.top() + 70.), "question", || {
        format!("Your move. {guide}")
    });
    let step = ((r.height() - 133.) / count as f32).min(108.);
    let mut pick = None;
    for (i, (action, child)) in node.choices().enumerate() {
        let name = action_name(action, cap, node.index() == 0);
        let pay = bb(child.bets()[actor] - node.bets()[actor]);
        let area = rect(
            r.left(),
            r.top() + 91. + step * i as f32,
            r.width(),
            step - 12.,
        );
        let b = keyed_button(ui, area, &name, None, ("move", i));
        label(ui, area.left_center() + vec2(21., 0.), i + 1, 16., MUTED);
        right(
            ui,
            area.right_center() - vec2(18., 0.),
            format!("Pay {pay} bb"),
            16.,
            TEXT,
        );
        b.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                b.enabled(),
                format!("{}. {name}. Pay {pay} big blinds", i + 1),
            )
        });
        if i == 0 && focus {
            b.request_focus();
        }
        if b.clicked() || shortcut(ui, [Key::Num1, Key::Num2, Key::Num3, Key::Num4][i]) {
            pick = Some(i);
        }
    }
    let rules = "Every board counts. Betting ends before the flop.";
    label(ui, r.left_bottom() - vec2(0., 10.), rules, 15., MUTED);
    readout(ui, r.with_min_y(r.bottom() - 30.), "rules", || rules.into());
    pick
}
